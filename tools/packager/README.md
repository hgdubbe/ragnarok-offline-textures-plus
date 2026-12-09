# textures-plus packager

Rust tool that builds a category-filtered GRF pair from the two 2× world
archives. It replaces the full-pack Python repack for the common case:
pick texture categories, get a valid, usable `textures-plus-01.grf` /
`textures-plus-02.grf` pair with `verification.json` next to it. Two
front-ends share one build library: a terminal TUI/CLI
(`textures-plus-packager.exe`) and a windowed GUI (`textures-plus-gui.exe`).

## What it does

1. Opens the two source GRFs (`--grf1`, `--grf2`) and reads the material
   catalog (`data\texture\ragnarok-materials\index.json`) from whichever
   archive carries it.
2. Filters by the selected categories:
   - world textures (`data\texture\**` outside materials) are kept only when
     their catalog category is selected;
   - the four uncategorized textures (`backside`, `backtrans`, `water010`,
     `water810`) are always kept;
   - height PNGs ride along with their category (the in-game relief sliders
     set them to 0 when unwanted — nothing is lost);
   - the sprite `.spr`/`.act` pairs and palette `.pal` overwrites are gated
     by a seventh `sprites` category (40,153 sprite/animation pairs + 3,435
     palettes, all in archive 01); switching it off leaves the client on the
     base `data.grf` originals;
   - every other payload is copied verbatim.
3. Writes a fresh, size-balanced archive pair (GRF v2, two files because the
   format's 32-bit offsets cap a single file below the pack size) plus a
   regenerated `index.json`.
4. Verifies every output: table round-trip, per-payload SHA-256 re-read from
   the output **and** from its recorded source location, row agreement with
   the source tables, and a byte-exact regenerated catalog. Only then is
   `verification.json` written.

Kept payloads are byte-for-byte copies; only `index.json` is generated. The
record layout, size budget and verification rigor mirror
`tools/refresh-height-grfs.py`.

## Build

```powershell
cargo build --release   # -> target/release/textures-plus-packager.exe  (TUI + CLI)
                        # -> target/release/textures-plus-gui.exe       (GUI)
```

Rust 2021 edition; dependencies: anyhow, crossterm, eframe/egui, encoding_rs,
flate2, rayon, ratatui, rfd, serde_json, sha2. The crate is one shared library
(`build`, `catalog`, `grf`) plus two binaries that drive it.

## Usage

### TUI (default, no arguments)

Place the executable next to the two source GRFs and run it:

```
textures-plus-packager.exe
```

It detects the two `*.grf` files next to the executable (or in the current
directory), shows the category list with per-category texture counts, and
builds into the first free `output`/`output-1`/… directory beside the
sources. Everything works through keys and mouse — no text input:

- `↑`/`↓`/`Tab` move, `space`/`enter` toggle and activate
- `a` select all, `n` clear, `v` toggle output verification (on by default)
- `q`/`esc` quit; `esc` during a build cancels it (the in-progress output is
  removed — nothing half-built stays)

The build screen shows live phase, unit/byte progress and elapsed time; the
done screen reports sizes, SHA-256 digests, verification counts and keeps
dropped-texture tallies.

### GUI (`textures-plus-gui.exe`)

A separate windowed exe for the same job — no terminal needed. It auto-detects
the two source GRFs next to the executable (or in the current directory); the
**Browse…** buttons let you point at any source folder and any output folder:

- **Source folder** / **Output folder** cards each have a **Browse…** picker;
  choosing a source folder re-reads the archives and reloads the categories;
- the window lists the texture categories with counts; tick the ones you want
  (all on by default), with `Select all` / `Clear` shortcuts;
- **Build GRF** runs the build on a worker thread; the screen shows live phase,
  progress and elapsed time, and **Cancel** aborts and removes the half-written
  pair; **Verify output** (checked by default) toggles the re-read/re-hash pass;
- when done it reports each archive's size, SHA-256 and verification counts,
  with **Open output folder** and **Build again**.

It uses the exact same build pipeline and verification as the TUI/CLI. The
output folder defaults to the first free `output`/`output-1`/… directory beside
the sources; the picker overrides it.

### Headless CLI (automation and verification)

```
textures-plus-packager.exe --grf1 A.grf --grf2 B.grf --select rock,prop --out DIR
textures-plus-packager.exe --list-categories --grf1 A.grf --grf2 B.grf
```

- `--select` takes a comma-separated category list (default: all categories
  plus `sprites`): `building`, `flora`, `ground`, `paving`, `prop`, `rock`,
  `sprites`.
- `--no-verify` skips the re-read/re-hash pass — identical output bytes, just
  unconfirmed (same as the TUI `v` toggle and the GUI checkbox).
- `--out` must not already contain the outputs; a failed build cleans up its
  half-written pair so the next run can reuse the directory.
- `--list-categories` prints the per-category entry counts plus the `sprites`
  row.

## Notes

- Catalog keys resolve to GRF entry names by trying UTF-8 and then EUC-KR
  (WHATWG `euc-kr`, the label the client decodes with) encodings of the
  backslash path — this resolves all 5,430 catalog entries against the
  height512 pack.
- A failed or cancelled build never leaves a usable-looking half pair behind.
- Source archives are only ever read; outputs are written to `.grf.partial`
  and renamed into place after a successful write.