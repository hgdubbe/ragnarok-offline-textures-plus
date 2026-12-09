# Install the complete Textures+ 512 pack

1. Download `Textures-plus-512.7z.001` through `Textures-plus-512.7z.005` into one folder. Keep the filenames unchanged. The first four volumes are 1.9 GiB each; the fifth holds the remainder. These are pieces of one archive, not separate installs.
2. In 7-Zip, open **only** `Textures-plus-512.7z.001` and choose **Extract**. 7-Zip reads the remaining parts automatically. From Windows Command Prompt: `"C:\Program Files\7-Zip\7z.exe" x Textures-plus-512.7z.001 -oTextures-plus-512`. Compare the downloads and extracted files against `SHA256SUMS.txt` with PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath '<file>'`.
3. Quit Ragnarok Offline. Back up the old Textures+ folder **outside** `state\mods`. Extract the included `Textures-plus-512-controls.zip` into `%APPDATA%\Ragnarok Offline\state\mods` so `eG-Textures-plus\mod.json` is directly inside it. Do not layer this over the old preview: its loose height maps override the GRFs.
4. In Ragnarok Offline **Client Resources**, set `official_data.grf` to `ragnarok-2x-world-01-height512.grf` and `rdata.grf` to `ragnarok-2x-world-02-height512.grf`. Keep your existing base `data.grf` in its own field. The base game archive is not part of this download.
5. Enable `eG-Textures-plus` in **Settings → Mods**, apply, and reopen the game. In game, open **Esc → Graphics Enhanced → Textures+**.
