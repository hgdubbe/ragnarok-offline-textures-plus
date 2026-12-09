"""Rebuild packed height maps from the mounted GRFs, never editing them.
Usage: python tools/build-packed-heights.py SOURCE_PROJECT OUTPUT_DIR GRF [GRF ...]
Supply GRFs highest precedence first. Requires Pillow and NumPy and the
asset build's nature_textures.py for reading GRF v2 entries.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageFilter

SIZE = 512
PREFIX = 'data/texture/ragnarok-materials/'


def render(source, role):
    with Image.open(BytesIO(source)) as image:
        small = image.convert('RGBA').resize((SIZE, SIZE), Image.Resampling.LANCZOS)
    rgba = np.asarray(small)
    gray = small.convert('L')
    ink = np.asarray(gray, dtype=np.float32) / 255
    low = np.asarray(gray.filter(ImageFilter.GaussianBlur(SIZE * 5 / 128)), dtype=np.float32) / 255
    mid = np.asarray(gray.filter(ImageFilter.GaussianBlur(SIZE * 1.5 / 128)), dtype=np.float32) / 255
    local = ink - low
    if role in ('paving', 'building', 'rock'):
        gap = np.clip((-local - .018) * 4.2, 0, .70)
        relief = .64 - .56 * gap + np.clip((ink - mid) * .34, -.10, .10)
    elif role == 'flora':
        opaque = (rgba[:, :, 3] >= 128) & ~((rgba[:, :, 0] > 243) & (rgba[:, :, 1] < 13) & (rgba[:, :, 2] > 243))
        relief = np.where(opaque, .54 + np.clip(local * .45, -.13, .13), .46)
    else:
        relief = .55 + np.clip(local * 1.20, -.24, .22)
    image = Image.fromarray(np.rint(np.clip(relief, 0, 1) * 255).astype(np.uint8))
    out = BytesIO()
    image.save(out, format='PNG', compress_level=6)
    return out.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source_project', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('grfs', nargs='+', type=Path)
    args = parser.parse_args()
    sys.path.insert(0, str(args.source_project))
    from nature_textures import grf_index, read_grf
    mounts = [(grf, grf_index(grf)) for grf in args.grfs]

    def read(path):
        for grf, index in mounts:
            if path in index:
                return read_grf(grf, path)
        raise FileNotFoundError(path)

    packed = json.loads(read(PREFIX + 'index.json'))
    stock = {}
    for _, index in mounts:
        if PREFIX + 'stock-world.json' in index:
            stock = json.loads(read(PREFIX + 'stock-world.json'))
            break
    authored_path = args.output / 'stock-buildings.json'
    authored = json.loads(authored_path.read_bytes()) if authored_path.exists() else {}
    items = [(key, entry) for key, entry in packed.items() if entry[1] and key not in stock and key not in authored]
    # Order reads by archive/offset to avoid random disk seeks.
    order = {}
    for i, (_, index) in reversed(list(enumerate(mounts))):
        order.update({k.removeprefix('data/texture/'): (i, row[-1]) for k, row in index.items() if k.startswith('data/texture/')})
    items.sort(key=lambda pair: order[pair[0]])
    args.output.mkdir(parents=True, exist_ok=True)

    def build(pair):
        key, entry = pair
        role, original, *extra = entry
        result = render(read('data/texture/' + key), role)
        name = sha256(result).hexdigest()[:28] + '-' + role + '.png'
        return key, [role, name, *extra], result

    done = {}
    written = set()
    with ThreadPoolExecutor(max_workers=4) as pool:
        for key, entry, data in pool.map(build, items):
            if entry[1] not in written:
                target = args.output / entry[1]
                if target.exists() and target.read_bytes() != data:
                    raise ValueError(f'Hash collision: {target}')
                target.write_bytes(data)
                written.add(entry[1])
            done[key] = entry
    (args.output / 'packed-hd.json').write_text(json.dumps(done, ensure_ascii=False, sort_keys=True, separators=(',', ':')) + '\n', encoding='utf8')
    print(f'{len(done)} material paths, {len(written)} unique {SIZE}x{SIZE} maps; {len(packed)-len(done)} packed entries keep their existing overrides or exclusions', flush=True)


if __name__ == '__main__':
    main()
