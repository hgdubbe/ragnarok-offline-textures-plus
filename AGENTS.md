# Textures+ contributor and agent instructions

Textures+ is the Ragnarok Offline world texture and sprite overhaul with relief and parallax controls. The client mod can run on stock resources. The full install uses both Textures+ GRFs alongside the original resource archive. Make changes in this repository through the mod API. For installation, staging and rollback, use [docs/INSTALL-AGENT.md](docs/INSTALL-AGENT.md).

## Project and delivery

- Installed identity and directory name are both `eG-Textures-plus`. The manifest is `mod.json`. Keep that identity stable so the launcher and client retain settings across updates.
- The established private remote is `https://git.miniserver.home.arpa/hen/ragnarok-offline-textures-plus.git`. Work with the existing Git credential helper. Verify each pushed branch or tag independently with `git ls-remote`.
- Hindsight bank `Ragnarok` at `https://hindsight-api.miniserver.home.arpa` is the shared project memory. Recall topic-specific history before substantial work. Retain verified findings synchronously.
- Check the working tree before edits. Preserve other people's work and any unrelated graphics mods. Keep client and emulator source, saves, credentials, GRFs, and generated game profiles outside commits.

## Where to make changes

| Area | Entry point |
| --- | --- |
| In-game relief and parallax controls and saved values | `client/parallax-control.js` |
| Optional shared Escape menu and tabs | `client/graphics-enhanced.js` and the three `data/texture/ui/esc_graphics_enhanced_*.bmp` assets |
| Ground material classification, geometry and render pass | `client/index.js` |
| Placed model batches and render pass | `client/buildings.js` |
| Material catalogs and height image loading | `client/height-library.js` |
| Parallax and shading math, light direction | `client/lighting.js` |
| Existing scene-color capture used by the compositing pass | `client/surface-capture.js` |
| Legacy launcher values, in-game settings link, and mod requirements | `mod.json` |

## Art and archive changes

- Follow [docs/ASSET-PACK.md](docs/ASSET-PACK.md) for source locations, archive order, inventory, and native verification.
- Keep the sprite image and animation pair together. Preserve palette aliases, frame alignment, and the original sprite style. Rebuild from the verified source artwork when regenerating sprites.
- Change a bad world texture at its game asset path. Check the base art with parallax disabled to distinguish texture defects from shading. For cutouts, verify the transparency mask and the color at the opaque edge. Regenerate the matching height map when its color image changes materially.
- Verify both archive parts against the loose files and keep the original `data.grf` configured. Publish the two pack parts and checksums in the linked Forgejo package. Keep archive binaries out of Git history.

## Compatibility rules

- Textures+ can be the only enabled graphics mod, or a peer loaded before or after it can create Graphics Enhanced. Preserve one Escape entry, one window, and one tab per participating mod. Keep the shared `Symbol.for('ragnarok.graphics-enhanced.tabs.v1')` key, `graphicsTab(api, id, title)` contract, window ID, and button asset names compatible with independent copies in other mods. Each peer ships its own copy and assets. The tab ID for Textures+ is `textures-plus`.
- Keep `settingsPage` pointing to the launcher help page so legacy numeric
  settings still reach the plugin without a second editor. Preserve the
  `relief_strength` preference, legacy `surface_depth` fallback, and
  independent `parallax_by_material` preference. Partial saved preferences fall back to the previous global value. Keep the six category keys and the terrain upload order consistent. At zero, displacement stops for that material and relief shading still follows the launcher settings.
- Both terrain and placed models use catalog tags `building`, `paving`, `rock`, `flora`, `prop` and `ground`. Use `materialKey` for paths from game assets. Keep `flat` for surfaces that should skip the relief pass.
- Catalog entries are `[category, heightFilename, optionalDepthScale]`. Height images are 128 × 128 grayscale PNGs. Light pixels are raised and dark pixels recessed. Give a changed height image a new content-derived filename matching the loader pattern. Keep the base art's UV layout and cutouts. Prefer hand-checked height maps for surfaces such as brick, where color alone is a poor guide to depth.
- The packed `index.json` supplies broad coverage, `stock-world.json` adds optional stock mappings, and the included `stock-buildings.json` supplies authored overrides. Catalogs merge in that order, with later entries winning. Keep stock-resource operation available. The runtime falls back to base texture height where supported and uses the game's light direction when Living Light is absent.

## Verify and publish

1. Run `node --check` on the JavaScript you changed and `git diff --check`. Use the already installed runtime and tools.
2. Playtest the normal entry point in the actual Ragnarok Offline desktop app. Keep the test profile, ports and window isolated from the player's session. Open **Esc → Graphics Enhanced → Textures+** and check the affected controls. Test stock resources and the optional texture pack if your change touches either path.
3. When changing a category, hold the others still. Check 0%, a midrange value and 100%, then relaunch to verify persistence. Use a wall in Prontera and representative ground or models for the categories you touch. For menu changes, test Textures+ alone and after a second suite plugin creates the window. Label a test-only peer in the evidence.
4. Capture original in-game screenshots with the CRT filter off. For a visual comparison, hold the map, player position, zoom, camera angle, lighting and texture pack fixed and vary only the relevant slider. Record the map and setup. Put selected images in `docs/images` and link them from the README.
5. Build the install ZIP from the intended commit using the [agent runbook](docs/INSTALL-AGENT.md). Playtest an extracted copy. Publish the ZIP and its SHA-256 in a versioned release. Link both GRFs and their hashes from that release. Confirm the remote branch/tag and re-download the asset to validate its digest before reporting it delivered.
