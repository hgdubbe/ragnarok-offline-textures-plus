//! Category-gated pack build: read the two source height512 GRFs, filter
//! world textures, height PNGs and the material catalog by the selected
//! categories, then write a verified `<stem>-01.grf` / `<stem>-02.grf` pair.
//!
//! Gating policy (settled 2026-12-09 from the user's workflow spec):
//!   * world textures (`data\texture\**` outside materials) are kept only
//!     when their catalog category is selected; textures with no catalog
//!     entry (4 known: backside/backtrans/water010/water810) are always kept;
//!   * height PNGs ride along with their category — kept only when the
//!     catalog entry referencing them survived;
//!   * the material catalog is regenerated from the filtered entries;
//!   * sprite `.spr`/`.act` pairs and palette `.pal` overwrites are gated by
//!     the `sprites` pseudo-category (off → the client falls back to the base
//!     `data.grf` originals); every other payload is copied verbatim.
//!
//! Kept payloads are byte-for-byte copies; only `index.json` is generated.
//! The builder mirrors `tools/refresh-height-grfs.py`: same record layout,
//! same size budget, same verification rigor (per-payload SHA-256 re-read).

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::AtomicBool,
        Arc, Mutex,
    },
};

use anyhow::{bail, Context, Result};

use crate::{
    catalog::{self, Catalog},
    grf::{self, Archive, Payload, PayloadLoc, Row, Unit, HEADER},
};

/// GRF entry-name prefixes (backslashes — the file table uses them).
pub const TEXTURE_PREFIX: &[u8] = b"data\\texture\\";
pub const MATERIALS_PREFIX: &[u8] = b"data\\texture\\ragnarok-materials\\";
pub const CATALOG_NAME: &[u8] = b"data\\texture\\ragnarok-materials\\index.json";

/// Sprite/palette overwrite entries — gated by the `sprites` pseudo-category.
/// Measured on the height512 pack: 80,306 `.spr`/`.act` pairs + 3,435 `.pal`,
/// all inside source archive 01.
pub const SPRITE_PREFIX: &[u8] = b"data\\sprite\\";
pub const PALETTE_PREFIX: &[u8] = b"data\\palette\\";

/// Pseudo-category (absent from the material catalog): gates the sprite and
/// palette overwrites. Lives in `Options::selected` like any category; off →
/// the client falls back to the base `data.grf` originals.
pub const SPRITES_CATEGORY: &str = "sprites";

/// Output file stem: `<stem>-01.grf`, `<stem>-02.grf`, `verification.json`.
pub const OUT_STEM: &str = "textures-plus";

/// Lifecycle phases shared with the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Planning,
    Writing,
    Verifying,
    Done,
    Failed,
}

/// Build progress, polled by the TUI while a build runs on a worker thread.
#[derive(Clone, Debug)]
pub struct Progress {
    pub phase: Phase,
    pub message: String,
    pub units_done: usize,
    pub units_total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            phase: Phase::Loading,
            message: String::new(),
            units_done: 0,
            units_total: 0,
            bytes_done: 0,
            bytes_total: 0,
        }
    }
}

pub type SharedProgress = Arc<Mutex<Progress>>;

pub fn shared_progress() -> SharedProgress {
    Arc::new(Mutex::new(Progress::default()))
}

fn set(progress: &SharedProgress, phase: Phase, message: impl Into<String>) {
    let mut p = progress.lock().unwrap();
    p.phase = phase;
    p.message = message.into();
}

#[derive(Debug)]
pub struct Options {
    /// The two source archives: [01, 02].
    pub sources: [PathBuf; 2],
    pub output_dir: PathBuf,
    pub selected: HashSet<String>,
    /// Re-read + re-hash every payload after writing. Slow on multi-GB packs;
    /// skipping it writes identical bytes, just leaves them unconfirmed.
    pub verify: bool,
}

#[derive(Debug)]
pub struct ArchiveReport {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub entries: usize,
    pub unique_payloads: usize,
    pub unchanged_entries: usize,
    pub added_entries: usize,
    pub payloads_verified: usize,
    /// False when the re-read/re-hash pass was skipped (`Options::verify`).
    pub verified: bool,
}

#[derive(Debug)]
pub struct BuildReport {
    pub selected: Vec<String>,
    pub catalog_before: usize,
    pub catalog_after: usize,
    pub per_category: BTreeMap<String, usize>,
    pub world_kept: usize,
    pub world_dropped: usize,
    pub uncategorized_kept: usize,
    pub height_kept: usize,
    pub height_dropped: usize,
    pub sprites_kept: usize,
    pub sprites_dropped: usize,
    pub other_kept: usize,
    pub archives: Vec<ArchiveReport>,
    pub output_dir: PathBuf,
}

/// EUC-KR bytes for `s` (WHATWG `euc-kr`, the label the client decodes with).
fn euc_kr_bytes(s: &str) -> Vec<u8> {
    let (cow, _, _) = encoding_rs::EUC_KR.encode(s);
    cow.into_owned()
}

/// Run the full build: open sources, filter, write both archives, verify and
/// write `verification.json` next to them. Progress is published through
/// `progress` for the TUI; `cancel` aborts during the write phase.
pub fn build(
    opts: &Options,
    cancel: &AtomicBool,
    progress: SharedProgress,
) -> Result<BuildReport> {
    set(&progress, Phase::Loading, "Opening source archives…");
    let a0 = Archive::open(&opts.sources[0])?;
    let a1 = Archive::open(&opts.sources[1])?;
    let mut src_files = [
        File::open(&opts.sources[0])?,
        File::open(&opts.sources[1])?,
    ];

    // ---- Catalog: locate, load, check, filter, regenerate. ----
    set(&progress, Phase::Planning, "Reading material catalog…");
    let mut owner: Option<(usize, Row)> = None;
    for (i, a) in [&a0, &a1].into_iter().enumerate() {
        for e in &a.entries {
            if e.name == CATALOG_NAME {
                owner = Some((i, e.row));
            }
        }
    }
    let (ci, cat_row) = owner.context("neither source archive contains index.json")?;
    let cat_comp = [&a0, &a1][ci].read_payload(&mut src_files[ci], &cat_row)?;
    let cat_json =
        grf::inflate(&cat_comp).context("index.json payload decompression failed")?;
    let full: Catalog = catalog::load(&cat_json)?;
    let catalog_before = full.len();
    let per_category = catalog::category_counts(&full);
    let categorized: usize = per_category.values().sum();
    if categorized != catalog_before {
        bail!(
            "{} of {catalog_before} catalog entries carry no usable [category, heightfile] value",
            catalog_before - categorized
        );
    }
    let filtered = catalog::filter(&full, &opts.selected);
    let catalog_after = filtered.len();
    let keep_hf = catalog::height_files(&filtered);
    let new_cat_json = catalog::serialize(&filtered)?;
    let new_cat_blob = grf::deflate(&new_cat_json, 6)?;

    // ---- Map world-texture entry names to catalog categories. ----
    // Mirrors the client's materialKey(): entry names are EUC-KR/cp949 bytes
    // with backslashes; catalog keys are decoded text with forward slashes.
    // probe5-coverage.py proved this encode direction resolves 5430/5430.
    let mut all_names: HashSet<&[u8]> =
        HashSet::with_capacity(a0.entries.len() + a1.entries.len());
    for e in a0.entries.iter().chain(a1.entries.iter()) {
        all_names.insert(e.name.as_slice());
    }
    let mut entry_category: HashMap<Vec<u8>, String> = HashMap::with_capacity(catalog_before);
    let mut unresolved: Vec<String> = Vec::new();
    for (key, val) in &full {
        let Some((cat, _)) = catalog::entry_parts(val) else {
            continue; // counted above; cannot happen after the check
        };
        let rel = key.replace('/', "\\");
        let mut hit: Option<Vec<u8>> = None;
        for cand in [rel.as_bytes().to_vec(), euc_kr_bytes(&rel)] {
            let mut name = Vec::with_capacity(TEXTURE_PREFIX.len() + cand.len());
            name.extend_from_slice(TEXTURE_PREFIX);
            name.extend_from_slice(&cand);
            if all_names.contains(name.as_slice()) {
                hit = Some(name);
                break;
            }
        }
        match hit {
            Some(name) => {
                entry_category.insert(name, cat.to_string());
            }
            None => unresolved.push(key.clone()),
        }
    }
    if !unresolved.is_empty() {
        bail!(
            "{} catalog keys do not resolve to a GRF entry (first: {}) — encoding mismatch?",
            unresolved.len(),
            unresolved[0]
        );
    }

    // ---- Classify entries into kept units per archive. ----
    set(&progress, Phase::Planning, "Planning filtered entry set…");
    let mut units: [Vec<Unit>; 2] = [Vec::new(), Vec::new()];
    let mut world_kept = 0usize;
    let mut world_dropped = 0usize;
    let mut uncategorized_kept = 0usize;
    let mut height_kept = 0usize;
    let mut height_dropped = 0usize;
    let mut sprites_kept = 0usize;
    let mut sprites_dropped = 0usize;
    let mut other_kept = 0usize;
    for (i, a) in [&a0, &a1].into_iter().enumerate() {
        for e in &a.entries {
            let name = e.name.as_slice();
            let row = e.row;
            let keep = if name == CATALOG_NAME {
                false // the old catalog is replaced by the regenerated one
            } else if let Some(rest) = name.strip_prefix(MATERIALS_PREFIX) {
                let hf = String::from_utf8_lossy(rest);
                let k = keep_hf.contains(&*hf);
                if k {
                    height_kept += 1;
                } else {
                    height_dropped += 1;
                }
                k
            } else if name.starts_with(TEXTURE_PREFIX) {
                match entry_category.get(name) {
                    Some(cat) => {
                        let k = opts.selected.contains(cat);
                        if k {
                            world_kept += 1;
                        } else {
                            world_dropped += 1;
                        }
                        k
                    }
                    None => {
                        // Uncategorized world texture (backside/backtrans,
                        // water010/810): never category-gated, always kept.
                        uncategorized_kept += 1;
                        true
                    }
                }
            } else if name.starts_with(SPRITE_PREFIX) || name.starts_with(PALETTE_PREFIX) {
                // Sprite .spr/.act pairs and palette .pal overwrites: gated by
                // the sprites pseudo-category; off = base data.grf originals.
                let k = opts.selected.contains(SPRITES_CATEGORY);
                if k {
                    sprites_kept += 1;
                } else {
                    sprites_dropped += 1;
                }
                k
            } else {
                other_kept += 1;
                true
            };
            if keep {
                units[i].push(Unit {
                    name: e.name.clone(),
                    stored: row.stored,
                    raw: row.raw,
                    payload: Payload::Copy {
                        src: i,
                        offset: row.offset,
                    },
                });
            }
        }
    }
    units[1].push(Unit {
        name: CATALOG_NAME.to_vec(),
        stored: new_cat_blob.len() as u32,
        raw: new_cat_json.len() as u32,
        payload: Payload::Generated(new_cat_blob),
    });

    // ---- Output paths: refuse to clobber anything. ----
    std::fs::create_dir_all(&opts.output_dir)
        .with_context(|| format!("creating {}", opts.output_dir.display()))?;
    let out_paths = [
        opts.output_dir.join(format!("{OUT_STEM}-01.grf")),
        opts.output_dir.join(format!("{OUT_STEM}-02.grf")),
    ];
    for p in &out_paths {
        if p.exists() {
            bail!(
                "{} already exists — move it aside or pick another output directory",
                p.display()
            );
        }
    }

    let units_total: usize = units[0].len() + units[1].len();
    let bytes_total: u64 = units
        .iter()
        .flat_map(|u| u.iter())
        .map(|u| u64::from(u.stored))
        .sum();
    {
        let mut p = progress.lock().unwrap();
        p.units_total = units_total;
        p.bytes_total = bytes_total;
    }

    let unchanged: Vec<usize> = units
        .iter()
        .map(|u| {
            u.iter()
                .filter(|x| matches!(x.payload, Payload::Copy { .. }))
                .count()
        })
        .collect();
    let added: Vec<usize> = units
        .iter()
        .map(|u| {
            u.iter()
                .filter(|x| matches!(x.payload, Payload::Generated(_)))
                .count()
        })
        .collect();

    // ---- Write both archives. ----
    let headers = [&a0.header, &a1.header];
    let mut written = Vec::with_capacity(2);
    let mut base = 0usize;
    for (i, out) in out_paths.iter().enumerate() {
        let label = out
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| out.display().to_string());
        set(&progress, Phase::Writing, format!("Writing {label}…"));
        let start = base;
        let prog = progress.clone();
        let mut on_unit = move |idx: usize, stored: u64| {
            let mut p = prog.lock().unwrap();
            p.units_done = start + idx;
            p.bytes_done += stored;
        };
        let w = grf::write_archive(
            out,
            headers[i],
            &units[i],
            &mut src_files,
            cancel,
            &mut on_unit,
        )?;
        written.push(w);
        base += units[i].len();
    }

    // ---- Verify (optional). ----
    let mut reports = Vec::with_capacity(2);
    if opts.verify {
        set(&progress, Phase::Verifying, "Verifying output archives…");
        let mut src_by_name: HashMap<&[u8], (usize, Row)> =
            HashMap::with_capacity(a0.entries.len() + a1.entries.len());
        for (i, a) in [&a0, &a1].into_iter().enumerate() {
            for e in &a.entries {
                if src_by_name
                    .insert(e.name.as_slice(), (i, e.row))
                    .is_some()
                {
                    bail!(
                        "entry {:?} exists in both source archives",
                        String::from_utf8_lossy(e.name.as_slice())
                    );
                }
            }
        }
        for (i, w) in written.into_iter().enumerate() {
            let expected = if i == 1 {
                Some(new_cat_json.as_slice())
            } else {
                None
            };
            reports.push(verify_archive(
                &w,
                &mut src_files,
                &src_by_name,
                expected,
                unchanged[i],
                added[i],
            )?);
        }
    } else {
        set(
            &progress,
            Phase::Verifying,
            "Verification skipped — archives written as-is",
        );
        for (i, w) in written.into_iter().enumerate() {
            let label = w
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| w.path.display().to_string());
            reports.push(ArchiveReport {
                file: label,
                bytes: w.bytes,
                sha256: String::new(),
                entries: w.entries.len(),
                unique_payloads: w.unique_payloads,
                unchanged_entries: unchanged[i],
                added_entries: added[i],
                payloads_verified: 0,
                verified: false,
            });
        }
    }

    // ---- verification.json + report. ----
    let mut selected_sorted: Vec<String> = opts.selected.iter().cloned().collect();
    selected_sorted.sort();

    let verification = serde_json::json!({
        "sources": [
            opts.sources[0].display().to_string(),
            opts.sources[1].display().to_string(),
        ],
        "selected_categories": selected_sorted.clone(),
        "verified": opts.verify,
        "catalog": {
            "entries_before": catalog_before,
            "entries_after": catalog_after,
            "per_category": serde_json::to_value(&per_category)?,
        },
        "kept": {
            "world_textures": world_kept,
            "uncategorized_textures": uncategorized_kept,
            "height_pngs": height_kept,
            "sprite_palette_entries": sprites_kept,
            "other_entries": other_kept,
        },
        "dropped": {
            "world_textures": world_dropped,
            "height_pngs": height_dropped,
            "sprite_palette_entries": sprites_dropped,
        },
        "archives": reports
            .iter()
            .map(|r| serde_json::json!({
                "file": r.file,
                "bytes": r.bytes,
                "sha256": r.sha256,
                "entries": r.entries,
                "unique_payloads": r.unique_payloads,
                "unchanged_entries": r.unchanged_entries,
                "added_entries": r.added_entries,
                "payloads_verified": r.payloads_verified,
                "verified": r.verified,
            }))
            .collect::<Vec<_>>(),
    });
    let vpath = opts.output_dir.join("verification.json");
    std::fs::write(&vpath, serde_json::to_vec_pretty(&verification)?)
        .with_context(|| format!("writing {}", vpath.display()))?;

    let report = BuildReport {
        selected: selected_sorted,
        catalog_before,
        catalog_after,
        per_category,
        world_kept,
        world_dropped,
        uncategorized_kept,
        height_kept,
        height_dropped,
        sprites_kept,
        sprites_dropped,
        other_kept,
        archives: reports,
        output_dir: opts.output_dir.clone(),
    };

    {
        let mut p = progress.lock().unwrap();
        p.phase = Phase::Done;
        p.units_done = units_total;
        p.bytes_done = bytes_total;
        p.message = format!(
            "Built {} — {} entries{}",
            opts.output_dir.display(),
            report.archives.iter().map(|r| r.entries).sum::<usize>(),
            if opts.verify {
                ", all payloads verified"
            } else {
                " (verification skipped)"
            }
        );
    }
    Ok(report)
}

/// Re-open a written archive and prove it: table round-trip, payload hashes
/// (output side and source side), row agreement with the source table, and
/// (for the archive carrying it) a byte-exact regenerated catalog.
fn verify_archive(
    w: &grf::WrittenArchive,
    src_files: &mut [File],
    src_by_name: &HashMap<&[u8], (usize, Row)>,
    expected_catalog: Option<&[u8]>,
    unchanged: usize,
    added: usize,
) -> Result<ArchiveReport> {
    let label = w
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| w.path.display().to_string());

    // 1. Table round-trip: re-parsed rows must equal written rows exactly.
    let re = Archive::open(&w.path)?;
    if re.entries.len() != w.entries.len() {
        bail!(
            "{label}: re-parsed {} entries but wrote {}",
            re.entries.len(),
            w.entries.len()
        );
    }
    for (oe, (wn, wr)) in re.entries.iter().zip(w.entries.iter()) {
        if oe.name != *wn || oe.row != *wr {
            bail!(
                "{label}: table row mismatch for {:?}",
                String::from_utf8_lossy(wn)
            );
        }
    }

    // 2. Payload hashes: every materialized payload is re-read from the
    //    output and compared against its written-bytes SHA-256; copied
    //    payloads are also re-read from their recorded source location.
    let mut f_out = File::open(&w.path)?;
    let mut payloads_verified = 0usize;
    for po in &w.payload_map {
        f_out.seek(SeekFrom::Start(HEADER as u64 + u64::from(po.offset)))?;
        let mut buf = vec![0u8; po.stored as usize];
        f_out
            .read_exact(&mut buf)
            .with_context(|| format!("{label}: short payload at offset {}", po.offset))?;
        if grf::sha256_digest(&buf) != po.sha256 {
            bail!("{label}: payload at offset {} failed hash check", po.offset);
        }
        if let PayloadLoc::Copy { src, src_offset } = po.loc {
            let sf = src_files
                .get_mut(src)
                .with_context(|| format!("{label}: missing source handle {src}"))?;
            sf.seek(SeekFrom::Start(HEADER as u64 + u64::from(src_offset)))?;
            let mut sbuf = vec![0u8; po.stored as usize];
            sf.read_exact(&mut sbuf)
                .with_context(|| format!("{label}: short source payload {src}@{src_offset}"))?;
            if grf::sha256_digest(&sbuf) != po.sha256 {
                bail!(
                    "{label}: source payload {src}@{src_offset} no longer matches (file changed mid-build?)"
                );
            }
        }
        payloads_verified += 1;
    }

    // 3. Every copied row agrees with its source entry's sizes (catches a
    //    plan that paired a name with the wrong payload record).
    for e in &re.entries {
        if e.name == CATALOG_NAME {
            continue; // regenerated, no source counterpart
        }
        let (si, srow) = *src_by_name
            .get(e.name.as_slice())
            .with_context(|| {
                format!(
                    "{label}: {:?} has no source entry",
                    String::from_utf8_lossy(&e.name)
                )
            })?;
        if e.row.stored != srow.stored || e.row.raw != srow.raw {
            bail!(
                "{label}: entry {:?} row differs from source archive {si}",
                String::from_utf8_lossy(&e.name)
            );
        }
    }

    // 4. The regenerated catalog must be byte-exact.
    if let Some(expected) = expected_catalog {
        let cat = re
            .entries
            .iter()
            .find(|e| e.name == CATALOG_NAME)
            .context(format!("{label}: output is missing index.json"))?;
        f_out.seek(SeekFrom::Start(HEADER as u64 + u64::from(cat.row.offset)))?;
        let mut comp = vec![0u8; cat.row.stored as usize];
        f_out.read_exact(&mut comp)?;
        let json =
            grf::inflate(&comp).context(format!("{label}: catalog payload decompression failed"))?;
        if json != expected {
            bail!("{label}: regenerated catalog bytes differ from the plan");
        }
    }

    let sha256 = grf::sha256_file(&w.path)?;
    Ok(ArchiveReport {
        file: label,
        bytes: w.bytes,
        sha256,
        entries: re.entries.len(),
        unique_payloads: w.unique_payloads,
        unchanged_entries: unchanged,
        added_entries: added,
        payloads_verified,
        verified: true,
    })
}

// ---- shared app helpers (used by the TUI and the GUI binaries) ----------

/// Human-readable byte count.
pub fn fmt_bytes(b: u64) -> String {
    const GIB: u64 = 1 << 30;
    const MIB: u64 = 1 << 20;
    if b >= GIB {
        format!("{:.2} GiB", b as f64 / GIB as f64)
    } else {
        format!("{:.1} MiB", b as f64 / MIB as f64)
    }
}

/// One catalog category with its texture count.
#[derive(Debug)]
pub struct CategoryRow {
    pub name: String,
    pub count: usize,
}

/// All `.grf` files directly inside `dir` (unreadable entries are skipped).
fn grfs_in(dir: &Path) -> Result<Vec<PathBuf>> {
    Ok(fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.eq_ignore_ascii_case("grf"))
                .unwrap_or(false)
        })
        .collect())
}

/// Locate the two source archives: next to the executable first, then cwd.
pub fn detect_sources() -> Result<[PathBuf; 2]> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            dirs.push(d.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd);
    }
    dirs.dedup();
    for d in &dirs {
        let mut found = grfs_in(d)?;
        if found.len() == 2 {
            found.sort();
            return Ok([found[0].clone(), found[1].clone()]);
        }
        if found.len() > 2 {
            bail!(
                "found {} .grf files in {} — the pack must contain exactly two source archives",
                found.len(),
                d.display()
            );
        }
    }
    bail!(
        "no source archives found — put the two Textures+ 512 GRF files \
         next to this tool and run it again"
    )
}

/// Locate the two source archives inside one specific directory (GUI folder picker).
pub fn detect_sources_in(dir: &Path) -> Result<[PathBuf; 2]> {
    let mut found = grfs_in(dir)?;
    match found.len() {
        2 => {
            found.sort();
            Ok([found[0].clone(), found[1].clone()])
        }
        n if n > 2 => bail!(
            "found {n} .grf files in {} — the pack must contain exactly two source archives",
            dir.display()
        ),
        _ => bail!(
            "no .grf files in {} — choose the folder that holds the two source archives",
            dir.display()
        ),
    }
}

/// Read the material catalog from whichever source archive carries it, and
/// count the sprite/palette overwrite entries for the `sprites` row. Both
/// archives are scanned either way.
pub fn load_categories(sources: &[PathBuf; 2]) -> Result<Vec<CategoryRow>> {
    let mut json: Option<Vec<u8>> = None;
    let mut sprite_entries = 0usize;
    for s in sources {
        let a = grf::Archive::open(s)?;
        for e in a.entries.iter() {
            if e.name.starts_with(SPRITE_PREFIX) || e.name.starts_with(PALETTE_PREFIX) {
                sprite_entries += 1;
            }
            if json.is_none() && e.name == CATALOG_NAME {
                let mut f = File::open(s)?;
                f.seek(SeekFrom::Start(grf::HEADER as u64 + u64::from(e.row.offset)))?;
                let mut buf = vec![0u8; e.row.stored as usize];
                f.read_exact(&mut buf)?;
                json = Some(grf::inflate(&buf)?);
            }
        }
    }
    let json = json.context("neither source archive contains index.json")?;
    let cat = catalog::load(&json)?;
    let mut rows: Vec<CategoryRow> = catalog::category_counts(&cat)
        .into_iter()
        .map(|(name, count)| CategoryRow { name, count })
        .collect();
    if sprite_entries > 0 {
        rows.push(CategoryRow {
            name: SPRITES_CATEGORY.to_string(),
            count: sprite_entries,
        });
    }
    Ok(rows)
}

/// First `output`-style directory that does not already hold a built pair.
pub fn pick_out_dir(base: &Path) -> PathBuf {
    for i in 0..1000 {
        let dir = if i == 0 {
            base.to_path_buf()
        } else {
            let mut name = base.file_name().unwrap_or_default().to_os_string();
            name.push(format!("-{i}"));
            base.with_file_name(name)
        };
        let a = dir.join(format!("{OUT_STEM}-01.grf"));
        let b = dir.join(format!("{OUT_STEM}-02.grf"));
        if !a.exists() && !b.exists() {
            return dir;
        }
    }
    base.to_path_buf()
}

/// Remove half-written outputs (including `.grf.partial` leftovers) after a
/// failed or cancelled build, so the next run can reuse the directory.
pub fn cleanup_outputs(dir: &Path) {
    for i in 1..=2 {
        let stem = format!("{OUT_STEM}-0{i}.grf");
        let _ = std::fs::remove_file(dir.join(&stem));
        let _ = std::fs::remove_file(dir.join(format!("{stem}.partial")));
    }
}

/// Open a folder in the system file manager (best effort).
pub fn open_folder(path: &Path) {
    #[cfg(windows)]
    let _ = Command::new("explorer").arg(path).spawn();
    #[cfg(not(windows))]
    let _ = Command::new("xdg-open").arg(path).spawn();
}