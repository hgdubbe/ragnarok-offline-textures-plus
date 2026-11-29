# Agent installation and verification

[Module README](../README.md) · [Suite modules](../README.md#suite-modules)

**Install ID:** `eG-Textures-plus` · **Effect settings:** Esc → Graphics Enhanced → Textures+

**On this page:** [Locate the target](#locate-the-target) · [Stage and install](#stage-and-install) · [Build from Git](#build-from-git)

A full Textures+ installation combines the controls ZIP, both asset GRFs,
and the user's original Ragnarok Offline resources. The mod requires
Ragnarok Offline 1.8.5 or later. The ZIP adds the Graphics Enhanced tab and
shaders. The GRFs add the world texture upscale, 2× sprites, and height maps.
Use the controls-only path when the user explicitly wants stock art.

## Locate the target

Confirm the user's actual Ragnarok Offline install and selected profile. The standard Windows profile root is `%APPDATA%\Ragnarok Offline`, with mods under `state\mods`. Follow the active profile if it uses `RAGNAROK_OFFLINE_HOME` or an explicit state root. Check its existing `state\mods` and `client.json` locally without exposing them. Preserve the user's running window, saves, configuration and GRFs.

## Stage and install

1. Open the [Textures+ release](https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus/releases/tag/v1.3.1) with account access to the private Forgejo repo. Download the ZIP and both linked GRFs. Compare the ZIP hash with the release checksum and the GRFs with the linked `asset-manifest.json` or `SHA256SUMS.txt`. For an existing local installation, reuse matching files instead of downloading a second copy. Extract the ZIP outside the active profile.
2. For an older release ZIP, its root and manifest may still be `Textures+`; rename both to `eG-Textures-plus` before installing. For a package from current main, verify both already match `eG-Textures-plus`. Confirm `client/index.js`, `client/graphics-enhanced.js`, and the three `data/texture/ui/esc_graphics_enhanced_*.bmp` files are present.
3. Prefer a staged playtest before installing to the normal profile. To upgrade, keep a dated backup outside `state\mods`. Rename or move the previous `eG-Textures-plus` folder to that backup, then install the staged directory as `state\mods\eG-Textures-plus`. Check the final layout is `state\mods\eG-Textures-plus\mod.json`. A previous `terrain-relief` install should be backed up outside the mod directory to avoid loading two relief implementations. Preserve other mods.
4. Keep the original `data.grf` configured. Mount `ragnarok-2x-world-01.grf` as `official_data.grf` and `ragnarok-2x-world-02.grf` as `rdata.grf` in Client Resources. Store both beside the original and back up the previous resource selections. The two pack files load ahead of the original. The serialized keys are `official_grf` and `rdata_grf`. See the [asset pack notes](ASSET-PACK.md).
5. On first install, open the launcher's **Settings → Mods**, enable **eG-Textures-plus**, and choose **Apply**. Preserve the user's current enabled state on updates. Changes take effect on launch or after Apply has rebuilt the client assets. If the player's game is open, leave it alone and arrange verification in an isolated profile.
6. Confirm the launcher recognizes the expected version. In game, press **Esc → Graphics Enhanced → Textures+**. Expect one shared menu button, four Relief shading sliders, and six Parallax strength sliders. Test Buildings at 0% and 100% with Natural ground at 0%. Close and relaunch the test client to confirm settings persist. For the full install, verify the generated archive order, the packed material index, a replacement terrain texture, and a rebuilt sprite with its matching animation in the native client.
7. Record the installation and GRF paths, version, digests, and actual validation. For rollback, remove the staged update from the active mod directory, restore the backed-up folder and reopen the game. Restore the previous client resource selections and enabled state if they changed.

## Build from Git

From the repository root, use the exact commit or release tag you intend to ship. The prefix controls the folder name inside the ZIP.

```powershell
git archive --format=zip --prefix="eG-Textures-plus/" --output="eG-Textures-Plus-controls.zip" HEAD client data mod.json LICENSE
Get-FileHash -Algorithm SHA256 -LiteralPath "eG-Textures-Plus-controls.zip"
```

Write the ZIP outside the worktree if convenient. Extract and verify it before uploading. Compare the actual downloaded asset with the published SHA-256 after upload. The ZIP command packages the controls. Publish the verified world and sprite GRFs through the linked Forgejo package and expose both download links in the release.
