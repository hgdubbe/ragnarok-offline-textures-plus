//! Texture Pack Builder — CLI/TUI binary.
//!
//! No arguments: the interactive TUI (the shipped default experience).
//! With arguments: the headless build CLI for verification and automation.
//! The GUI is a separate binary (`src/gui.rs` → `textures-plus-gui.exe`).
#![allow(dead_code)]

use textures_plus_packager::{build, catalog, grf};

mod tui;

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{bail, Context, Result};

use crate::build::{Options, Phase, SharedProgress};

fn main() {
    if let Err(e) = run(std::env::args().skip(1).collect()) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn arg_at(args: &[String], i: usize, what: &str) -> Result<String> {
    args.get(i)
        .cloned()
        .with_context(|| format!("{what} expects a value"))
}

fn print_help() {
    println!(
        "textures-plus-packager — build a filtered Textures+ 512 GRF pair\n\n\
         usage:\n  \
           --grf1 <path>     first source archive  (default: the two *.grf in cwd)\n  \
           --grf2 <path>     second source archive\n  \
           --out <dir>       output directory (must not already contain the outputs)\n  \
           --select <list>   comma-separated categories to include (default: all,\n  \
                             building,flora,ground,paving,prop,rock,sprites)\n  \
           --no-verify       skip the output re-read/re-hash pass (faster, unconfirmed)\n  \
           --list-categories print categories with counts and exit\n  \
           --help            this text\n"
    );
}

fn run(args: Vec<String>) -> Result<()> {
    // No arguments: the interactive TUI is the shipped experience.
    if args.is_empty() {
        return tui::run();
    }

    // ---- argument parsing ----
    let mut grf1: Option<PathBuf> = None;
    let mut grf2: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut select: Option<Vec<String>> = None;
    let mut list_categories = false;
    let mut no_verify = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--grf1" => {
                i += 1;
                grf1 = Some(PathBuf::from(arg_at(&args, i, "--grf1")?));
            }
            "--grf2" => {
                i += 1;
                grf2 = Some(PathBuf::from(arg_at(&args, i, "--grf2")?));
            }
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(arg_at(&args, i, "--out")?));
            }
            "--select" => {
                i += 1;
                let v = arg_at(&args, i, "--select")?;
                select = Some(
                    v.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
            "--list-categories" => list_categories = true,
            "--no-verify" => no_verify = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            other => bail!("unknown argument: {other} (see --help)"),
        }
        i += 1;
    }

    // ---- resolve sources ----
    let sources: [PathBuf; 2] = match (grf1, grf2) {
        (Some(a), Some(b)) => [a, b],
        _ => {
            // Default: the two *.grf files in the current directory.
            let mut found: Vec<PathBuf> = std::fs::read_dir(".")?
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    (p.extension().map(|x| x == "grf").unwrap_or(false)).then_some(p)
                })
                .collect();
            found.sort();
            if found.len() != 2 {
                bail!(
                    "found {} .grf files in the current directory — pass --grf1/--grf2 explicitly",
                    found.len()
                );
            }
            [found[0].clone(), found[1].clone()]
        }
    };
    for s in &sources {
        if !s.is_file() {
            bail!("source archive not found: {}", s.display());
        }
    }

    // ---- catalog pre-check: validate --select / serve --list-categories ----
    if select.is_some() || list_categories {
        let rows = build::load_categories(&sources)?;
        let known: HashSet<String> = rows.iter().map(|r| r.name.clone()).collect();
        if list_categories {
            let cat_total: usize = rows
                .iter()
                .filter(|r| r.name != build::SPRITES_CATEGORY)
                .map(|r| r.count)
                .sum();
            println!("categories ({} catalog entries):", cat_total);
            for r in &rows {
                if r.name != build::SPRITES_CATEGORY {
                    println!("  {:<10} {:>6}", r.name, r.count);
                }
            }
            for r in &rows {
                if r.name == build::SPRITES_CATEGORY {
                    println!(
                        "  {:<10} {:>6}  sprite/palette overwrites (off = base data.grf originals)",
                        r.name, r.count
                    );
                }
            }
            return Ok(());
        }
        let want = select.take().unwrap();
        let mut unknown = Vec::new();
        for w in &want {
            if !known.contains(w) {
                unknown.push(w.clone());
            }
        }
        if !unknown.is_empty() {
            let mut names: Vec<&str> = known.iter().map(|s| s.as_str()).collect();
            names.sort();
            bail!(
                "unknown categories: {} (known: {})",
                unknown.join(", "),
                names.join(", ")
            );
        }
        select = Some(want);
    }

    let out_dir = out.context("--out <dir> is required")?;

    // ---- run the build ----
    let selected: HashSet<String> = match select {
        Some(v) => v.into_iter().collect(),
        None => {
            // Default: everything in the catalog, plus the sprites row.
            let cat_json = read_catalog_json(&sources)?;
            let full = crate::catalog::load(&cat_json)?;
            let mut sel: HashSet<String> =
                crate::catalog::category_counts(&full).keys().cloned().collect();
            sel.insert(build::SPRITES_CATEGORY.to_string());
            sel
        }
    };

    let opts = Options {
        sources,
        output_dir: out_dir,
        selected,
        verify: !no_verify,
    };
    let progress: SharedProgress = build::shared_progress();
    let cancel = Arc::new(AtomicBool::new(false));

    // Progress printer on a side thread; the build runs on the main thread.
    let prog = progress.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let printer = thread::spawn(move || {
        let mut window = Instant::now();
        let mut last = String::new();
        while !stop2.load(Ordering::Relaxed) {
            let line = {
                let p = prog.lock().unwrap();
                match p.phase {
                    Phase::Writing => {
                        let pct = if p.units_total > 0 {
                            100.0 * p.units_done as f64 / p.units_total as f64
                        } else {
                            0.0
                        };
                        format!(
                            "[writing] {:>6}/{:<6} units · {:>9}/{:<9} · {:>5.1}%",
                            p.units_done,
                            p.units_total,
                            build::fmt_bytes(p.bytes_done),
                            build::fmt_bytes(p.bytes_total),
                            pct
                        )
                    }
                    _ => format!("[{:?}] {}", p.phase, p.message),
                }
            };
            if line != last {
                eprint!("\r{line:<96}");
                last = line;
            }
            if window.elapsed().as_secs() >= 1 {
                eprintln!(); // commit the live line; keeps the log scrollable
                window = Instant::now();
                last.clear();
            }
            thread::sleep(Duration::from_millis(150));
        }
    });

    let report = build::build(&opts, &cancel, progress);
    stop.store(true, Ordering::Relaxed);
    let _ = printer.join();
    eprintln!();
    let report = match report {
        Ok(r) => r,
        Err(e) => {
            // A failed build must not leave a half-written pair behind: it
            // would block the next run's "outputs must not exist" check.
            for i in 1..=2 {
                let _ = std::fs::remove_file(
                    opts.output_dir.join(format!("{}-0{}.grf", build::OUT_STEM, i)),
                );
            }
            return Err(e);
        }
    };

    // ---- final report ----
    println!();
    println!(
        "selected {} categories: {}",
        report.selected.len(),
        report.selected.join(", ")
    );
    println!(
        "catalog: {} -> {} entries ({} kept per-category totals)",
        report.catalog_before, report.catalog_after, report.catalog_after
    );
    for (k, n) in &report.per_category {
        println!("  {k:<10} {n:>6}");
    }
    println!(
        "kept: {} world textures ({} uncategorized), {} height PNGs, {} sprite/palette entries, {} other entries",
        report.world_kept + report.uncategorized_kept,
        report.uncategorized_kept,
        report.height_kept,
        report.sprites_kept,
        report.other_kept
    );
    println!(
        "dropped: {} world textures, {} height PNGs, {} sprite/palette entries",
        report.world_dropped, report.height_dropped, report.sprites_dropped
    );
    for a in &report.archives {
        println!();
        println!("--- {} ---", a.file);
        println!("  size:     {}", build::fmt_bytes(a.bytes));
        println!(
            "  entries:  {} ({} copied + {} added)",
            a.entries, a.unchanged_entries, a.added_entries
        );
        if a.verified {
            println!("  sha256:   {}", a.sha256);
            println!(
                "  payloads: {} unique, all {} re-hashed OK",
                a.unique_payloads, a.payloads_verified
            );
        } else {
            println!("  sha256:   (verification skipped)");
            println!(
                "  payloads: {} unique (not re-verified)",
                a.unique_payloads
            );
        }
    }
    println!();
    println!("verification.json written to {}", report.output_dir.display());
    println!("OK");
    Ok(())
}

/// Load the material catalog JSON from whichever source archive contains it.
fn read_catalog_json(sources: &[PathBuf; 2]) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut owners = Vec::new();
    for (i, s) in sources.iter().enumerate() {
        let a = crate::grf::Archive::open(s)?;
        for e in &a.entries {
            if e.name == build::CATALOG_NAME {
                owners.push((i, e.row));
            }
        }
    }
    let (ci, row) = owners
        .into_iter()
        .next()
        .context("neither source archive contains index.json")?;
    let mut f = std::fs::File::open(&sources[ci])?;
    std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(crate::grf::HEADER as u64 + u64::from(row.offset)))?;
    let mut buf = vec![0u8; row.stored as usize];
    f.read_exact(&mut buf)?;
    crate::grf::inflate(&buf).context("index.json payload decompression failed")
}