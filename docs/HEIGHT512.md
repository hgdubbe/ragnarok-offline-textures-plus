# Textures+ 512-pixel height pack

Use the controls ZIP paired with the refreshed two-part art pack. It contains the shader and the small authored stock fallback, not a loose copy of the packed library. The two archives serve the new maps from `data/texture/ragnarok-materials/index.json`; keep the original base `data.grf` mounted last. An older preview ZIP contains a loose `packed-hd.json` and would override the new archive catalog. Replace that preview rather than installing over it.

The ground atlas uses one channel at the native height-map size. Both terrain and model passes reduce the additional relief shading to 45% of its prior strength, without changing the parallax ray calculation. Stock-only authored overrides are unchanged. Packed maps retain the original material categories and UV layout. Height levels are rounded to fit the two GRF v2 files; the 512 × 512 spatial resolution is retained.

Build the loose inputs with `tools/build-packed-heights.py` using the exact mounted archive order. Then run `python tools/refresh-height-grfs.py OUTPUT_DIR LOOSE_MAP_DIR 8 OLD_GRf_01 OLD_GRf_02`, with `OUTPUT_DIR` a new directory. The script preserves original files, verifies the compressed payloads of all non-height entries, and decodes every added map before making the two final GRFs available. `verification.json` records their byte lengths and SHA-256 digests.

Mount `ragnarok-2x-world-01-height512.grf` as `official_grf`, `ragnarok-2x-world-02-height512.grf` as `rdata_grf`, and the original base archive as `data_grf`. Keep the old pair for rollback.
