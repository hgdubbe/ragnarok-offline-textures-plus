"""Repack existing GRFs with 512px height maps; preserve other compressed payloads verbatim."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from functools import partial
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import struct
import sys
import zlib
from PIL import Image

HEADER = 46
RECORD = struct.Struct('<IIIBI')
PREFIX = b'data\\texture\\ragnarok-materials\\'
LIMIT = 0xfff00000


def index(path):
    with path.open('rb') as f:
        h = f.read(HEADER)
        if len(h) != HEADER or not h.startswith(b'Master of Magic'):
            raise ValueError(f'Invalid archive: {path}')
        offset, seed, count, version = struct.unpack_from('<IIII', h, 30)
        assert version == 0x200
        f.seek(HEADER + offset)
        n, raw_n = struct.unpack('<II', f.read(8))
        table = zlib.decompress(f.read(n))
    assert len(table) == raw_n
    rows = {}
    i = 0
    while i < raw_n:
        j = table.index(0, i)
        name = table[i:j]
        row = RECORD.unpack_from(table, j + 1)
        assert name not in rows and row[3] == 1 and row[0] <= row[1]
        rows[name] = row
        i = j + 1 + RECORD.size
    assert len(rows) == count-seed-7
    return rows


def digest(data):
    return hashlib.sha256(data).hexdigest()


def packed_read(f, row):
    f.seek(HEADER + row[4]); raw=f.read(row[0]); assert len(raw)==row[0]; return raw


def encode(name, source, encoded, step):
    with Image.open(source / name) as im:
        assert im.size == (512,512) and im.mode == 'L'
        # Tight GRF v2 address space: small, bounded height quantization, not spatial downsampling.
        original=im.tobytes()
        levels=[min(255,step*round(i/step)) for i in range(256)]
        assert max(abs(i-x) for i,x in enumerate(levels))<=step//2
        image=im.point(levels)
        buf=io.BytesIO(); image.save(buf,format='PNG',optimize=True); raw=buf.getvalue()
        check=Image.open(io.BytesIO(raw)); assert check.tobytes()==original.translate(bytes(levels))
    role=name.split('-',1)[1]; new=digest(raw)[:28]+'-'+role
    packed=zlib.compress(raw,3); target=encoded/new
    try:
        with target.open('xb') as f:f.write(packed)
    except FileExistsError:
        pass
    return name,(new,len(packed),len(raw))


def build(output, paths, source, step):
    assert len(paths)==2 and all(p.is_file() for p in paths)
    output.mkdir(exist_ok=False,parents=True)
    rows=[index(p) for p in paths]
    old_catalog_name=PREFIX+b'index.json'
    owner=next(i for i,r in enumerate(rows) if old_catalog_name in r)
    with paths[owner].open('rb') as f: old=json.loads(zlib.decompress(packed_read(f,rows[owner][old_catalog_name])))
    new=json.loads((source/'packed-hd.json').read_bytes())
    assert {k:v[0::2] for k,v in old.items()}=={k:v[0::2] for k,v in new.items()}
    image_names=sorted({v[1] for v in new.values()}); assert all(re.fullmatch(r'[0-9a-f]{28}-[a-z]+\.png',n) for n in image_names)
    encoded=output/'.encoded'; encoded.mkdir()
    with ThreadPoolExecutor(max_workers=8) as pool:
        mapped=dict(pool.map(partial(encode,source=source,encoded=encoded,step=step),image_names))
    print('Encoded',len(image_names),'maps;',len({v[0] for v in mapped.values()}),'distinct',flush=True)
    for row in new.values(): row[1]=mapped[row[1]][0]
    catalog=json.dumps(new,ensure_ascii=False,separators=(',',':')).encode()
    obsolete={PREFIX+v[1].encode() for v in old.values()}|{old_catalog_name}
    keep=[{k:v for k,v in r.items() if k not in obsolete} for r in rows]
    assert not keep[0].keys() & keep[1].keys()
    sizes=[sum(v[0] for v in set(r.values())) for r in keep]
    fresh=[{},{}]
    pngs={v[0]:v[1:] for v in mapped.values()}
    catpack=zlib.compress(catalog,6)
    (encoded/'index.json').write_bytes(catpack)
    fresh[1][old_catalog_name]=('index.json',len(catpack),len(catalog));sizes[1]+=len(catpack)
    for name,(n,raw_n) in sorted(pngs.items(),key=lambda x:-x[1][0]):
        i=min(range(2),key=sizes.__getitem__)
        fresh[i][PREFIX+name.encode()]=(name,n,raw_n);sizes[i]+=n
    if max(sizes)>=LIMIT-12_000_000:
        raise ValueError(f'Packed payloads do not fit two GRF v2 files: {sizes}')
    report={'source':[str(p) for p in paths],'materials':len(new),'categories':dict(Counter(v[0] for v in new.values())),'maps':len(pngs),'width':512,'height':512,'quantization_step':step,'catalog_sha256':digest(catalog),'archives':[]}
    for i, (src, original, additions) in enumerate(zip(paths,keep,fresh),1):
        out=output/f'ragnarok-2x-world-{i:02}-height512.grf'; tmp=out.with_suffix('.grf.partial'); target={}; seen={}; source_hashes={}
        print('Repacking',out.name,flush=True)
        with src.open('rb') as f, tmp.open('xb') as g:
            header=f.read(HEADER); g.write(header)
            for name,row in sorted(original.items(),key=lambda item:item[1][4]):
                if row not in seen:
                    data=packed_read(f,row); source_hashes[row]=hashlib.sha256(data).digest()
                    seen[row]=(row[0],row[0],row[2],row[3],g.tell()-HEADER); g.write(data)
                target[name]=seen[row]
            for key,(name,n,raw_n) in additions.items():
                assert key not in target
                target[key]=(n,n,raw_n,1,g.tell()-HEADER); payload=(encoded/name).read_bytes(); assert len(payload)==n; g.write(payload)
            offset=g.tell()-HEADER
            raw=b''.join(key+b'\0'+RECORD.pack(*r) for key,r in target.items()); table=zlib.compress(raw,6)
            g.write(struct.pack('<II',len(table),len(raw))); g.write(table); assert g.tell()<2**32
            g.seek(30);g.write(struct.pack('<III',offset,0,len(target)+7));g.flush();os.fsync(g.fileno())
        assert index(tmp)==target
        with tmp.open('rb') as g:
            for row,expected in source_hashes.items(): assert hashlib.sha256(packed_read(g,seen[row])).digest()==expected
            for key,(name,n,raw_n) in additions.items():
                raw=zlib.decompress(packed_read(g,target[key])); assert len(raw)==raw_n
                if name=='index.json':assert raw==catalog
                else:
                    assert name.startswith(digest(raw)[:28]+'-')
                    image=Image.open(io.BytesIO(raw));image.load();assert image.size==(512,512) and image.mode=='L'
        report['archives'].append(dict(file=out.name,bytes=tmp.stat().st_size,sha256=hashlib.file_digest(tmp.open('rb'),'sha256').hexdigest(),unchanged_entries=len(original),verified_unique_source_payloads=len(source_hashes),added_entries=len(additions)))
    for item in report['archives']:
        out=output/item['file']; out.with_suffix('.grf.partial').rename(out)
    (output/'verification.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')
    print(json.dumps(report,indent=2),flush=True)
    shutil.rmtree(encoded)


if __name__=='__main__':
    out,source,step,*paths=sys.argv[1:]
    build(Path(out),list(map(Path,paths)),Path(source),int(step))
