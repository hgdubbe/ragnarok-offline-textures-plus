# Agent installation and verification

The release ZIP contains one `Textures+` directory with the manifest, client code, data assets and license. The mod requires Ragnarok Offline 1.8.5 or later. Stock client resources already configured in the game are sufficient for a standalone install.

## Locate the target

Confirm the user's actual Ragnarok Offline install and selected profile. The standard Windows profile root is `%APPDATA%\Ragnarok Offline`, with mods under `state\mods`. Follow the active profile if it uses `RAGNAROK_OFFLINE_HOME` or an explicit state root. Check its existing `state\mods` and `client.json` locally without exposing them. Preserve the user's running window, saves, configuration and GRFs.

## Stage and install

1. Download the [release ZIP](https://git.miniserver.home.arpa/hen/ragnarok-offline-terrain-relief/releases/tag/v1.3.0) with account access to the private Forgejo repo. Compare its SHA-256 with the release checksum. Extract to a staging directory outside the active profile.
2. Verify the ZIP contains one `Textures+` directory. Confirm `mod.json` has `"name": "Textures+"` and the expected version. Confirm `client/index.js`, `client/graphics-enhanced.js` and the three `data/texture/ui/esc_graphics_enhanced_*.bmp` files are present.
3. Prefer a staged playtest before installing to the normal profile. To upgrade, keep a dated backup outside `state\mods`. Rename or move the previous `Textures+` folder to that backup, then install the staged directory as `state\mods\Textures+`. Check the final layout is `state\mods\Textures+\mod.json`. A previous `terrain-relief` install should be backed up outside the mod directory to avoid loading two relief implementations. Preserve other mods.
4. On first install, open the launcher's **Settings → Mods**, enable **Textures+**, and choose **Apply**. Preserve the user's current enabled state on updates. Changes take effect on launch or after Apply has rebuilt the client assets. If the player's game is open, leave it alone and arrange verification in an isolated profile.
5. Confirm the launcher recognizes the expected version. In game, press **Esc → Graphics Enhanced → Textures+**. Expect one shared menu button and six sliders. Test Buildings at 0% and 100% with Natural ground at 0%. Close and relaunch the test client to confirm settings persist.
6. Record the installation path, version, package digest and actual validation. For rollback, remove the staged update from the active mod directory, restore the backed-up folder and reopen the game. Restore the prior enabled state if it changed.

## Build from Git

From the repository root, use the exact commit or release tag you intend to ship. The prefix controls the folder name inside the ZIP.

```powershell
git archive --format=zip --prefix="Textures+/" --output="Textures-Plus-1.3.0.zip" v1.3.0 client data mod.json LICENSE
Get-FileHash -Algorithm SHA256 -LiteralPath "Textures-Plus-1.3.0.zip"
```

Write the ZIP outside the worktree if convenient. Extract and verify it before uploading. Compare the actual downloaded asset with the published SHA-256 after upload. The package contains the mod only. Any optional world texture GRFs are distributed separately.
