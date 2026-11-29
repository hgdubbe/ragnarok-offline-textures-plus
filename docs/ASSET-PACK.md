# Asset pack

[Module README](../README.md) · [Suite modules](../README.md#suite-modules)

**Install ID:** `eG-Textures-plus` · **Effect settings:** Esc → Graphics Enhanced → Textures+

**On this page:** [Contents and source](#contents-and-source) · [Install order and verification](#install-order-and-verification)

Textures+ 1.3.0 ships its 7.62 GiB art pack as two GRFs in the repository's
linked [Forgejo package](https://git.miniserver.home.arpa/hen/-/packages/generic/textures-plus-assets/1.3.0).
The [release](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/v1.3.1)
links both files and the checksums. The small ZIP installs the client controls.

## Contents and source

- 40,153 sprite image files and 40,153 matching animation files, rebuilt
  at 2× from the original client artwork. The archive also carries 3,435
  player palette files. A sprite and its animation file must be updated
  together.
- 5,434 replacement world textures. The original import came from the
  prior texture work's `bc7-2026-11-27` release and was converted to the
  formats and game paths Ragnarok Offline expects. The delivered revision
  includes updated sand and dirt, repaired magenta edges, and the Payon
  interior stone and tabletop fixes.
- 5,400 distinct height-map PNGs assigned to 5,430 material entries.
  The packed `data/texture/ragnarok-materials/index.json` maps texture names
  to height images. The color texture and the height map are separate.

The existing local build is at `E:\Ragnarok Sprite Rebuild`. Its `2x-loose\data`
directory has editable output. `world-texture-import.json` and
`archives\verification.json` describe the world and archive inventory.
`build\pack-world-grf.py` is the full packer. Use the report's verified archive
paths for publication. The original `data.grf` is the base resource.

## Install order and verification

| Layer | Client resource key | File |
| --- | --- | --- |
| Highest | `official_grf` | `ragnarok-2x-world-01.grf` |
| Second | `rdata_grf` | `ragnarok-2x-world-02.grf` |
| Base | `data_grf` | Original `data.grf` |

Verify the file lengths and hashes against the [asset manifest](asset-manifest.json)
or `SHA256SUMS.txt` before mounting both files. Keep the mod code in the
`eG-Textures-plus` mod folder and the GRFs beside the original resource archive.

On an isolated desktop profile, read back the generated `DATA.INI` to
confirm precedence. Check the native asset server returns the packed
material index, a replacement world texture, and a rebuilt sprite/animation
pair. In game, verify one outdoor terrain and one architecture scene plus
the appearance of an animated actor. The **Textures+** tab should expose six
independent parallax sliders and four relief shading controls on the complete install. See the
[agent installation runbook](INSTALL-AGENT.md).
