# Textures+

## What Textures+ does

Textures+ gives supported Ragnarok Offline surfaces more visible depth. On a
brick wall, the brick faces can catch light and the mortar can read as
recessed. It works with the game's existing terrain and models.

- **Relief shading** adds highlights and shadows within a texture. The
  launcher lets you adjust the strength for terrain, paving, buildings, and
  props.
- **Parallax** shifts details inside the texture as the viewing angle changes.
  The in-game sliders let you adjust buildings, paving, rocks, plants, props,
  and natural ground separately. You can give walls more depth while keeping
  dirt and grass flat.
- **Graphics Enhanced** is the in-game menu for these sliders. Textures+ can
  open it by itself. Other enabled graphics mods that support the menu
  share the same window as separate tabs.

## Install

1. Use **Ragnarok Offline 1.8.5 or later** with your usual game resources configured.
2. Download **Textures-Plus-1.3.0.zip** from the [Miniserver release](https://git.miniserver.home.arpa/hen/ragnarok-offline-terrain-relief/releases/tag/v1.3.0).
3. On Windows, open `%APPDATA%\Ragnarok Offline\state\mods` in File Explorer. If you use a custom game profile, open that profile's `state\mods` folder.
4. Extract the ZIP into `mods`. The final path must be `mods\Textures+\mod.json`, with `client` and `data` beside the manifest.
5. Open Ragnarok Offline **Settings**, enable **Textures+** under **Mods**, and choose **Apply**. Reopen the game if it was already open.
6. In game, press **Esc → Graphics Enhanced → Textures+**.

Textures+ works on its own with the stock game resources. Other enabled local graphics mods that support Graphics Enhanced appear as tabs in the same window. The optional world texture pack adds material coverage. Install that pack separately if you use it.

**Update or roll back.** Close the game and move the existing `Textures+` folder to a backup location outside `mods` before extracting a new copy. Keep the folder name `Textures+` to retain its saved settings. To roll back, restore the old folder and relaunch. To switch the effect off, disable Textures+ under **Mods** and choose **Apply**.

**Installing from Git?** Copy the repository's `client`, `data`, `mod.json` and `LICENSE` into a folder named `Textures+` inside `state\mods`. Agents should use the [installation and verification runbook](docs/INSTALL-AGENT.md).

## Controls

The six sliders apply as you drag and save independently after you release them. Your previous global parallax value supplies the initial setting for each material.

| Control | What it adjusts |
| --- | --- |
| Buildings | Catalogued building surfaces such as walls and roofs |
| Roads and paving | Streets, paving and other materials tagged as paving |
| Rocks | Rock and boulder surfaces |
| Plants | Foliage and other materials tagged as plants |
| Props | Furniture and other small objects |
| Natural ground | Terrain materials such as soil, grass and sand |

**For deeper walls and flatter ground**, raise Buildings and set Natural ground to **0%**. Set Roads and paving to 0% too if you want the streets flat. At 0%, the material keeps its relief shading and has no parallax displacement. Relief shading has separate strength settings in the launcher's **Mods** panel. A shading strength of zero disables that category's relief pass.

## In-game showcase

**Prontera, 217 / 225.** The camera, texture pack and relief shading are the same in both shots. Only Buildings parallax changes. These are matching crops of the wall at the right. Look at the mortar and the edges of the stones.

| Buildings at 0% | Buildings at 100% |
| --- | --- |
| ![Same Prontera wall with Buildings parallax off](docs/images/prontera-buildings-off.png) | ![Same Prontera wall with Buildings parallax at 100%](docs/images/prontera-buildings-on.png) |

![Graphics Enhanced open in Prontera with six independent parallax sliders](docs/images/graphics-enhanced-controls.png)

The comparison uses the optional world texture pack. With stock resources, the included Prontera height maps and supported stock materials still work. Coverage follows the material catalog and the mod's stock texture-name matching. Parallax changes the appearance within a surface. Its silhouette, collision and cast shadow follow the original geometry.

## Development

See [AGENTS.md](AGENTS.md) for the code map, material authoring rules, live test matrix and release procedure. The mod is distributed under the [GNU General Public License v3](LICENSE).
