# Textures+

The original texture supplies recessed details, lit edges, and fine grain. The effect shades those features on the original terrain and building surfaces. Mod Settings has independent strength controls for natural terrain, roads, and buildings. Set any strength to zero to turn off relief for that category.

Place the mod in the Textures+ folder under state/mods and enable it from Settings. Requires Ragnarok Offline 1.8.5 or later.

## Playtest of version 1.1.1

The installed desktop game drew natural terrain relief at Morroc Field, paving relief in Prontera, and building relief on Prontera's stone fortifications. The natural and road categories were checked independently against the live map data. Material support follows the asset names recognized by the mod.

![Natural ground relief on Morroc Field](docs/images/morroc-ground.png)

![Paving relief around Prontera fountain square](docs/images/prontera-roads.png)

![Stone wall with building relief along the right edge in Prontera](docs/images/prontera-wall.png)

## Material height and view depth

The material catalog is served at `/data/texture/ragnarok-materials/index.json`.
Keys are original texture paths relative to `data/texture`. Each value is
`[category, filename]`, with a 128 × 128 grayscale PNG in the same directory.
White represents a high surface. Black represents a recessed surface. A
missing height map uses the base texture as a fallback. Ground height maps
are loaded in a bounded GPU texture array. Static models load maps as needed.

The shader traces the viewing direction through the height map, samples the
base texture at the resulting position, and shades the slope in world space.
Living Light supplies sun and moon direction when active. Natural ground,
roads, buildings, and props each retain independent strength controls.
The pack catalog is supplemented by a stock-world catalog when installed.
A warehouse-specific catalog provides height maps for the original Prontera
façades, including pale recessed mortar. Stock colors still come from the
original GRF. The optional third field in a catalog entry scales depth for
the surface. A `flat` entry skips the relief pass for effects, glass and
other material that should appear flat.

In game, open **Escape → Graphics Enhanced → Textures+**. Adjust buildings,
roads and paving, rocks, plants, props, and natural ground separately. The
sliders apply as you drag and are saved independently. An existing global
setting supplies the initial value for each category. At 0%, the category
keeps its relief shading and draws without parallax displacement.

![Graphics Enhanced with the Textures+ tab open in Prontera](docs/images/graphics-enhanced-textures-plus-in-game.png)

These maps change how depth reads within a surface. The original geometry
continues to define silhouettes, collision, and cast shadows. Use a denser
replacement mesh for features that must protrude past an edge. Generated
height maps are editable starting points. Verify that highs and lows match
the depicted material before using them on a large scale.

## Graphics Enhanced tabs

A local graphics plugin can bundle `client/graphics-enhanced.js` and the three
`esc_graphics_enhanced_*.bmp` images under `data/texture/ui`. Call
`graphicsTab(api, stableId, title)` during client initialization and mount
the controls in the returned panel. The first active plugin creates the
window and Escape entry. Other plugins add tabs to that window.
