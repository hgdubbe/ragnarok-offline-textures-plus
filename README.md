# Textures+

Part of the **Graphics Enhanced** suite for Ragnarok Offline.

## Overview

Textures+ is the world texture and sprite overhaul for Ragnarok Offline. The
full install combines the two asset archives with the in-game relief and
parallax controls.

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


**World textures.** Grass, soil, and the repaired path on Prontera Field.

![Upscaled terrain and repaired dirt path on Prontera Field](docs/images/world-textures-in-game.png)

**2× sprites.** The previous 2× pass is on the left. The final rebuild from
the original art is on the right, with a player, Poring, wolf, and archer.
The monsters are in different animation frames in the two captures.

![Ragnarok Offline showing the previous 2× sprites beside the final original-derived 2× rebuild](docs/images/sprite-rebuild-in-game.png)

**Buildings parallax.** Prontera, 217 / 225. Both views use the same camera,
art pack, and relief shading. Only Buildings parallax changes. Look at the
mortar and the edges of the stones.

| Buildings at 0% | Buildings at 100% |
| --- | --- |
| ![Prontera wall with parallax off](docs/images/prontera-buildings-off.png) | ![The same wall with Buildings parallax at 100%](docs/images/prontera-buildings-on.png) |

![Textures+ relief shading sliders open in Prontera](docs/images/textures-plus-relief.png)

## Requirements

Ragnarok Offline **1.8.5 or later**. Renewal and Pre-Renewal. The full overhaul needs the two GRFs described in [Asset pack](docs/ASSET-PACK.md). The controls can also run on stock resources.

## Install and update

1. Quit Ragnarok Offline before replacing an existing package. Back up the old folder outside `state/mods`.
2. Put the package in `%APPDATA%/Ragnarok Offline/state/mods/eG-Textures-plus/` on Windows, with `mod.json` directly inside.
3. Open **Settings → Mods**, enable `eG-Textures-plus`, and apply. Use the launcher to install, enable, disable, or remove the mod; effect settings are only available in game.

<a id="install-the-full-overhaul"></a>
### Install the full overhaul

1. Use **Ragnarok Offline 1.8.5 or later** with your original game resources configured. Download the controls ZIP and both GRF files from the [Textures+ release](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/v1.3.1). The two GRFs total about **7.62 GiB**.
2. On Windows, open `%APPDATA%\Ragnarok Offline\state\mods` in File Explorer. If you use a custom game profile, use its `state\mods` folder.
3. Use the current source package, or rename both the top-level folder and `mod.json` name of the older release ZIP to `eG-Textures-plus` before extracting into `mods`. The final path is `mods\eG-Textures-plus\mod.json`, with `client` and `data` beside the manifest.
4. Place both GRFs beside your original `data.grf`. In the Ragnarok Offline **Client Resources** setup, select the files below. Keep a note of your old selections for rollback.
5. In **Settings → Mods**, enable **eG-Textures-plus** and choose **Apply**. Reopen the game to load the archives. In game, press **Esc → Graphics Enhanced → Textures+**.

| Client Resources field | Select this file |
| --- | --- |
| `official_data.grf` | `ragnarok-2x-world-01.grf` |
| `rdata.grf` | `ragnarok-2x-world-02.grf` |
| `data.grf` | Your original `data.grf` |

The first two files are parts of the same pack and go ahead of `data.grf` in
the lookup order. Use the [asset package and checksums](https://git.miniserver.home.arpa/hen/-/packages/generic/textures-plus-assets/1.3.0)
to verify both downloads. The controls ZIP can also be installed by itself
for supported relief on the original art. The two GRFs add the world and
sprite upgrades.

**Update or roll back.** Keep the installed folder named `eG-Textures-plus` to
preserve saved settings. Back up the old folder outside `mods` before
replacing it. To revert the art, restore the previous archive selections in
Client Resources and relaunch. Use **Settings → Mods** to switch the relief
and parallax controls off.

**Installing from Git?** Copy `client`, `data`, `settings`, `mod.json`, and `LICENSE` into
`state\mods\eG-Textures-plus` and mount the two asset archives as shown above. Agents
should follow the [installation and verification runbook](docs/INSTALL-AGENT.md).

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

[Details+](https://git.miniserver.home.arpa/hen/ragnarok-offline-details-plus) | [Light+](https://git.miniserver.home.arpa/hen/ragnarok-offline-light-plus) | **Textures+** | [Weather+](https://git.miniserver.home.arpa/hen/ragnarok-offline-weather-plus) | [Wildlife+](https://git.miniserver.home.arpa/hen/ragnarok-offline-wildlife-plus) | [Picture Controls+](https://git.miniserver.home.arpa/hen/ragnarok-offline-picture-controls-plus)

## Documentation

[Agents](AGENTS.md) · [Asset Pack](docs/ASSET-PACK.md) · [Install Agent](docs/INSTALL-AGENT.md)

<a id="development"></a>
### Development

See [AGENTS.md](AGENTS.md) for the code map, material authoring, live checks,
and release procedure. The [asset pack notes](docs/ASSET-PACK.md) record the
archive layout, sources, and validation. The mod code is distributed under
the [GNU General Public License v3](LICENSE).
