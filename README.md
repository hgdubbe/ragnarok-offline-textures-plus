# Textures+

Part of the **Graphics Enhanced** suite for Ragnarok Offline.

## Overview

Textures+ is the world texture and sprite overhaul for Ragnarok Offline. The
full install combines the two asset archives with the in-game relief and
parallax controls.

New to Textures+? The [User Guide](docs/USER-GUIDE.md) walks through download,
install, and the optional Texture Pack Builder in plain language.

<a id="what-textures-does"></a>
### What Textures+ does

| Part | What you get |
| --- | --- |
| **World textures** | 5,434 replacement world textures covering buildings, roads, props, plants, rocks, and natural ground. The pack includes repairs to problem sand and dirt textures, magenta cutout fringes, and Payon interior assets. |
| **2× sprites** | 40,153 sprite and animation pairs rebuilt from the original artwork, with 3,435 palette files. The rebuild gives characters and monsters cleaner edges and sharper readable shapes while keeping the original sprite style. |
| **Relief and parallax** | Relief shading adds highlights and shadows within the texture. Parallax shifts details inside the texture with the viewing angle, using material height maps where available. Six sliders let you adjust buildings, paving, rocks, plants, props, and natural ground independently. |

Textures+ can open **Graphics Enhanced** on its own. Other enabled graphics
mods that support the menu appear as tabs in the same window.

<a id="in-game-showcase"></a>
### In-game showcase

![Paving and surface detail at several gameplay zoom levels, with the Textures+ controls visible.](docs/images/textures-showcase.gif)

Paving and surface detail at several gameplay zoom levels, with the Textures+ controls visible.

**Sprite gallery**

![Character sprites on the town cobblestones](docs/images/sprites-showcase.png)

*The GIF cycles through captured screenshots; it is not gameplay video.*

## Requirements

Ragnarok Offline **1.8.5 or later**. Renewal and Pre-Renewal. The full overhaul needs the two GRFs described in [Asset pack](docs/ASSET-PACK.md). The controls can also run on stock resources.

## Full-pack downloads

Download all five volumes into the same folder. They are one archive containing the complete texture and sprite pack, both 512px GRFs, and the matching Textures+ controls.

[001](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/Textures-plus-512.7z.001) · [002](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/Textures-plus-512.7z.002) · [003](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/Textures-plus-512.7z.003) · [004](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/Textures-plus-512.7z.004) · [005](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/Textures-plus-512.7z.005)

[Release](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/install-512) · [Installation and reassembly manual](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/INSTALL.md) · [SHA-256 checksums](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/download/install-512/SHA256SUMS.txt)

1. Download `Textures-plus-512.7z.001` through `Textures-plus-512.7z.005` into one folder. Keep the filenames unchanged. The first four volumes are 1.9 GiB each; the fifth holds the remainder. These are pieces of one archive, not separate installs.
2. In 7-Zip, open **only** `Textures-plus-512.7z.001` and choose **Extract**. 7-Zip reads the remaining parts automatically. From Windows Command Prompt: `"C:\Program Files\7-Zip\7z.exe" x Textures-plus-512.7z.001 -oTextures-plus-512`. Compare the downloads and extracted files against `SHA256SUMS.txt` with PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath '<file>'`.
3. Quit Ragnarok Offline. Back up the old Textures+ folder **outside** `state\mods`. Extract the included `Textures-plus-512-controls.zip` into `%APPDATA%\Ragnarok Offline\state\mods` so `eG-Textures-plus\mod.json` is directly inside it. Do not layer this over the old preview: its loose height maps override the GRFs.
4. In Ragnarok Offline **Client Resources**, set `official_data.grf` to `ragnarok-2x-world-01-height512.grf` and `rdata.grf` to `ragnarok-2x-world-02-height512.grf`. Keep your existing base `data.grf` in its own field. The base game archive is not part of this download.
5. Enable `eG-Textures-plus` in **Settings → Mods**, apply, and reopen the game. In game, open **Esc → Graphics Enhanced → Textures+**.

## Texture Pack Builder (optional)

If you only want *some* categories — or want to keep the game's original sprites
instead of the rebuilt ones — the **Texture Pack Builder** rebuilds a
customized, smaller `textures-plus-01.grf` / `textures-plus-02.grf` pair from the
two source GRFs.

![Texture Pack Builder: choose the source folder, tick categories, set the output folder, then Build GRF.](docs/images/manual-builder.png)

Download `Texture-Pack-Builder-1.4.0.zip` from the
[1.4.0 release](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/v1.4.0),
put `textures-plus-gui.exe` (or the terminal `textures-plus-packager.exe`) in the
same folder as the two source GRFs, tick the categories you want, and press
**Build GRF**. Full steps are in the [User Guide](docs/USER-GUIDE.md).

## In-game controls

Open **Esc → Graphics Enhanced → Textures+**. Enabled suite modules share one window, with one tab per module. Settings belong to the game profile, not the launcher.

<a id="controls"></a>
### Controls

In **Esc → Graphics Enhanced → Textures+**, open **Relief shading** or
**Parallax strength**. Both groups update as you drag and save on release.

**Relief shading** has four sliders for Natural terrain, Roads and paving,
Buildings, and Rocks and props. At 0%, the relief pass is off for that group,
including its parallax. Migrated values are used as installation defaults. The launcher
still enables or disables the mod.

**Parallax strength** controls displacement separately for these six material
categories. Your previous global parallax value supplies their initial values.

| Control | What it adjusts |
| --- | --- |
| Buildings | Walls, roofs, and other supported building surfaces |
| Roads and paving | Streets, paving, and surfaces tagged as paving |
| Rocks | Rock and boulder surfaces |
| Plants | Foliage and other surfaces tagged as plants |
| Props | Furniture and other objects |
| Natural ground | Terrain surfaces such as soil, grass, and sand |

**For deeper walls and flatter ground**, raise Buildings and set Natural
ground to **0%**. Set Roads and paving to **0%** if you want the streets
flat too. At 0%, the category keeps its relief shading and loses parallax
displacement. Silhouettes, collision, and cast shadows follow the original geometry.

## Troubleshooting

If the tab is missing, confirm `eG-Textures-plus` is enabled, then reopen the game. For the full overhaul, verify both GRFs and their order in the asset-pack guide. The controls-only package works with stock resources.

## Suite modules

[Environment+](https://git.miniserver.home.arpa/hen/ragnarok-offline-environment-plus) | [Light+](https://git.miniserver.home.arpa/hen/ragnarok-offline-light-plus) | **Textures+** | [Picture Controls+](https://git.miniserver.home.arpa/hen/ragnarok-offline-picture-controls-plus)

## Documentation

[User Guide](docs/USER-GUIDE.md) · [Agents](AGENTS.md) · [Asset Pack](docs/ASSET-PACK.md) · [Install Agent](docs/INSTALL-AGENT.md)

<a id="development"></a>
### Development

See [AGENTS.md](AGENTS.md) for the code map, material authoring, live checks,
and release procedure. The [asset pack notes](docs/ASSET-PACK.md) record the
archive layout, sources, and validation. The mod code is distributed under
the [GNU General Public License v3](LICENSE).
