# Textures+ — User Guide

A plain-language guide to installing and using **Textures+** for Ragnarok
Offline, and to the optional **Texture Pack Builder** tool. No technical
knowledge required.

## What Textures+ is

Textures+ is a graphics overhaul for Ragnarok Offline. It replaces the game's
world textures with higher-resolution (2×) versions, rebuilds the character and
monster sprites, and adds in-game sliders for relief shading and parallax.

A full setup has three parts:

| Part | What it is | Size |
| --- | --- | --- |
| **Texture pack** | Upscaled world textures, rebuilt 2× sprites, palettes and height maps | ≈ 7.6 GiB |
| **The mod** | The in-game controls (the sliders) Textures+ adds | < 1 MB |
| **Texture Pack Builder** *(optional)* | A tool that rebuilds a *customized* pack if you only want some categories | ≈ 10 MB |

## What you need

- Ragnarok Offline **1.8.5 or later** (Renewal or Pre-Renewal).
- **7-Zip** (free) to open the pack archive.
- About **8 GiB** of free disk space for the pack.
- Your original Ragnarok Offline **`data.grf`** — the base game files you
  already have. The pack does **not** include them and the game will not start
  without them.

## Part 1 — Download

Open the **Textures+ 1.4.0** release and grab what you need:

- **Release (mod + builder tool):**
  [Forgejo](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/v1.4.0)
  · [GitHub](https://github.com/hgdubbe/ragnarok-offline-textures-plus/releases/tag/v1.4.0)
- **Texture pack** (the large archive, unchanged):
  [Forgejo `install-512`](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/install-512)
  · [GitHub `install-512`](https://github.com/hgdubbe/ragnarok-offline-textures-plus/releases/tag/install-512)

In the 1.4.0 release you will find:

- `eG-Textures-plus-1.4.0.zip` — the mod (the in-game controls).
- `Texture-Pack-Builder-1.4.0.zip` — the builder tool (optional, Part 4).
- `SHA256SUMS.txt` — checksums to verify your downloads.

The texture pack is split into five files
(`Textures-plus-512.7z.001` … `.005`). Download **all five** into the same
folder, keeping the filenames unchanged. They are **one archive in pieces**, not
five separate installs.

## Part 2 — Install the mod and the pack

![Client setup: Settings → Data Folders, then point official_data.grf, rdata.grf and your base data.grf.](images/manual-install.png)

1. **Extract the pack.** Install 7-Zip, then right-click
   `Textures-plus-512.7z.001` → **7-Zip → Extract**. 7-Zip reads the other four
   parts automatically. You get a folder containing the two GRF files
   (`ragnarok-2x-world-01-height512.grf`, `ragnarok-2x-world-02-height512.grf`)
   and a `Textures-plus-512-controls.zip`.
2. **Install the mod.** Close Ragnarok Offline. Extract
   `eG-Textures-plus-1.4.0.zip` (or the `Textures-plus-512-controls.zip` that
   came with the pack) into `%APPDATA%\Ragnarok Offline\state\mods`, so a folder
   named `eG-Textures-plus` — with `mod.json` directly inside it — sits in
   `state\mods`.
3. **Point the game at the pack.** In Ragnarok Offline open **Settings → Data
   Folders** (the picture above) and set:
   - `official_data.grf` → `ragnarok-2x-world-01-height512.grf`
   - `rdata.grf` → `ragnarok-2x-world-02-height512.grf`
   - leave your original **`data.grf`** in its own field (the base game —
     required).
4. **Enable the mod.** In **Settings → Mods**, tick **eG-Textures-plus**, press
   **Apply**, and reopen the game.

## Part 3 — Use it in game

Press **Esc → Graphics Enhanced → Textures+**. Two groups of sliders:

- **Relief shading** — four sliders (Natural terrain, Roads and paving,
  Buildings, Rocks and props) that add highlights and shadows inside textures.
- **Parallax strength** — six sliders (Buildings, Roads and paving, Rocks,
  Plants, Props, Natural ground) that add depth as the viewing angle changes.

Drag a slider and the change applies live; settings save when you let go. At
**0%** a category's effect is off. For deeper walls and flatter ground, raise
**Buildings** and set **Natural ground** to 0%. Settings are stored per game
profile.

## Part 4 — Optional: rebuild a customized pack (Texture Pack Builder)

The builder rebuilds the pack with only the categories you want — for example
skip the sprites, or keep only buildings and ground. It produces a new, smaller
`textures-plus-01.grf` / `textures-plus-02.grf` pair you can point the game at.

![Texture Pack Builder: choose the source folder, tick categories, set the output folder, then Build GRF.](images/manual-builder.png)

1. Put **`textures-plus-gui.exe`** (easiest) or **`textures-plus-packager.exe`**
   (terminal) in the **same folder as the two source GRFs** from the pack
   (`ragnarok-2x-world-01-height512.grf`, `ragnarok-2x-world-02-height512.grf`).
2. Double-click it. It finds the two GRFs automatically and lists the categories
   with their counts.
3. Tick the categories you want. All are on by default. **`sprites`** controls
   the character/monster sprites — untick it to keep the game's original sprites
   instead of the rebuilt ones.
4. Choose an output folder and press **Build GRF**. Leave **Verify output** on
   unless you want it faster — verification only re-checks the files, it does
   not change them.
5. When it finishes, point the game at the new pair (**Settings → Data
   Folders**): `official_data.grf` → `textures-plus-01.grf`, `rdata_grf` →
   `textures-plus-02.grf`. Keep your base `data.grf` unchanged.

## Troubleshooting

- **No Textures+ tab in game?** Confirm `eG-Textures-plus` is enabled in
  **Settings → Mods**, then reopen the game.
- **Game won't start or assets are missing?** Make sure your original `data.grf`
  is still set in its own field and both pack GRFs are set correctly.
- **Download looks corrupted?** Compare your files against `SHA256SUMS.txt`. In
  PowerShell: `Get-FileHash -Algorithm SHA256 -LiteralPath '<file>'`.
- **Want relief and parallax without the big pack?** Install only the mod
  (controls ZIP) — it works with your stock resources.