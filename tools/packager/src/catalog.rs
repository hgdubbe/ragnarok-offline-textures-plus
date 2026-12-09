//! The packed material catalog (`data\texture\ragnarok-materials\index.json`).
//!
//! Shape: flat JSON object mapping texture keys (`a/b.bmp`, forward slashes,
//! lowercase) to `[category, heightfile]` or `[category, heightfile, depth_scale]`.
//! Serialization mirrors the Python packer: compact separators, UTF-8,
//! non-ASCII unescaped, insertion order preserved.

use std::collections::{BTreeMap, HashSet};

use anyhow::{bail, Context, Result};
use serde_json::{Map, Value};

pub type Catalog = Map<String, Value>;

pub fn load(bytes: &[u8]) -> Result<Catalog> {
    let v: Value =
        serde_json::from_slice(bytes).context("index.json is not valid JSON")?;
    match v {
        Value::Object(m) => Ok(m),
        _ => bail!("index.json must be a JSON object"),
    }
}

/// Extract `(category, heightfile)` from a catalog value.
pub fn entry_parts(v: &Value) -> Option<(&str, &str)> {
    let arr = v.as_array()?;
    if arr.len() < 2 {
        return None;
    }
    let cat = arr[0].as_str()?;
    let hf = arr[1].as_str()?;
    Some((cat, hf))
}

/// Per-category entry counts, for the TUI and the report.
pub fn category_counts(map: &Catalog) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for v in map.values() {
        if let Some((cat, _)) = entry_parts(v) {
            *out.entry(cat.to_string()).or_insert(0) += 1;
        }
    }
    out
}

/// Keep only entries whose category is selected; preserves key order.
pub fn filter(map: &Catalog, selected: &HashSet<String>) -> Catalog {
    let mut out = Map::new();
    for (k, v) in map {
        if let Some((cat, _)) = entry_parts(v) {
            if selected.contains(cat) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// Height filenames referenced by a catalog map.
pub fn height_files(map: &Catalog) -> HashSet<String> {
    let mut out = HashSet::new();
    for v in map.values() {
        if let Some((_, hf)) = entry_parts(v) {
            out.insert(hf.to_string());
        }
    }
    out
}

/// Compact JSON bytes: no spaces, UTF-8, non-ASCII kept raw (ensure_ascii=False
/// equivalent), insertion order preserved (serde_json preserve_order).
pub fn serialize(map: &Catalog) -> Result<Vec<u8>> {
    serde_json::to_vec(map).context("serializing filtered catalog")
}