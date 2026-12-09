//! GRF v2 archive read/write for the Ragnarok Offline pack format.
//!
//! Layout (empirically verified against the shipped height512 pack and
//! tools/refresh-height-grfs.py):
//!   header 46 bytes: magic `Master of Magic\0` [0..16), filler [16..30),
//!     u32le table offset [30..34), seed [34..38), entry count [38..42),
//!     version 0x200 [42..46)
//!   file table at HEADER + offset: u32le compressed length, u32le raw length,
//!     then the zlib(level 6) table
//!   table rows: name \0 + <IIIBI> record (stored, dup, raw, flag=1, payload offset)
//!   payload: zlib blob located at HEADER + offset, `stored` bytes long
//!
//! `count` in the header equals entries + seed + 7 (mirrors the Python packer).

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::{bail, Context, Result};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};

pub const HEADER: usize = 46;
pub const MAGIC: &[u8] = b"Master of Magic";
/// u32 address-space budget, mirrors LIMIT in refresh-height-grfs.py.
pub const LIMIT: u64 = 0xfff0_0000;
/// Headroom reserved for the file table, mirrors the Python packer.
pub const HEADROOM: u64 = 12_000_000;
/// <IIIBI
pub const RECORD_SIZE: usize = 17;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Row {
    pub stored: u32,
    pub dup: u32,
    pub raw: u32,
    pub flag: u8,
    pub offset: u32,
}

#[derive(Debug)]
pub struct Entry {
    pub name: Vec<u8>,
    pub row: Row,
}

#[derive(Debug)]
pub struct Archive {
    pub path: PathBuf,
    pub header: [u8; HEADER],
    /// Entries in file-table order.
    pub entries: Vec<Entry>,
}

fn u32le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

pub fn inflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(data)
        .read_to_end(&mut out)
        .context("zlib decompression failed")?;
    Ok(out)
}

pub fn deflate(data: &[u8], level: u32) -> Result<Vec<u8>> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::new(level));
    enc.write_all(data)?;
    let out: Vec<u8> = enc.finish()?;
    Ok(out)
}

impl Archive {
    /// Parse a GRF v2 archive: header + file table. Payloads are not read.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut f = File::open(&path).with_context(|| format!("opening {}", path.display()))?;
        let mut header = [0u8; HEADER];
        f.read_exact(&mut header)
            .with_context(|| format!("{}: short header", path.display()))?;
        if !header.starts_with(MAGIC) {
            bail!("{}: not a GRF archive (bad magic)", path.display());
        }
        let table_off = u32le(&header[30..34]);
        let seed = u32le(&header[34..38]);
        let count = u32le(&header[38..42]);
        let version = u32le(&header[42..46]);
        if version != 0x200 {
            bail!(
                "{}: unsupported GRF version {version:#06x} (expected 0x200)",
                path.display()
            );
        }
        f.seek(SeekFrom::Start(HEADER as u64 + table_off as u64))?;
        let mut lenbuf = [0u8; 8];
        f.read_exact(&mut lenbuf)
            .with_context(|| format!("{}: short file table", path.display()))?;
        let comp_len = u32le(&lenbuf[0..4]);
        let raw_len = u32le(&lenbuf[4..8]);
        let mut comp = vec![0u8; comp_len as usize];
        f.read_exact(&mut comp)
            .with_context(|| format!("{}: truncated file table", path.display()))?;
        let table = inflate(&comp)
            .with_context(|| format!("{}: file table decompression failed", path.display()))?;
        if table.len() != raw_len as usize {
            bail!(
                "{}: file table length {} != header {} (corrupt)",
                path.display(),
                table.len(),
                raw_len
            );
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut seen: HashMap<&[u8], ()> = HashMap::new();
        let mut i = 0usize;
        while i < table.len() {
            let j = table[i..]
                .iter()
                .position(|&b| b == 0)
                .map(|p| i + p)
                .with_context(|| format!("{}: unterminated entry name", path.display()))?;
            let name = &table[i..j];
            if j + 1 + RECORD_SIZE > table.len() {
                bail!("{}: truncated record for entry {j}", path.display());
            }
            let row = Row {
                stored: u32le(&table[j + 1..j + 5]),
                dup: u32le(&table[j + 5..j + 9]),
                raw: u32le(&table[j + 9..j + 13]),
                flag: table[j + 13],
                offset: u32le(&table[j + 14..j + 18]),
            };
            if row.flag != 1 {
                bail!(
                    "{}: entry {:?} has flag {} (expected 1)",
                    path.display(),
                    String::from_utf8_lossy(name),
                    row.flag
                );
            }
            if seen.insert(name, ()).is_some() {
                bail!(
                    "{}: duplicate entry name in table",
                    path.display()
                );
            }
            entries.push(Entry {
                name: name.to_vec(),
                row,
            });
            i = j + 1 + RECORD_SIZE;
        }
        let expected = (count as i64) - (seed as i64) - 7;
        if entries.len() as i64 != expected {
            bail!(
                "{}: table holds {} entries but header count says {} (count {count}, seed {seed})",
                path.display(),
                entries.len(),
                expected
            );
        }
        Ok(Archive {
            path,
            header,
            entries,
        })
    }

    /// Read one compressed payload blob (not decompressed).
    pub fn read_payload(&self, f: &mut File, row: &Row) -> Result<Vec<u8>> {
        f.seek(SeekFrom::Start(HEADER as u64 + row.offset as u64))?;
        let mut buf = vec![0u8; row.stored as usize];
        f.read_exact(&mut buf)
            .with_context(|| format!("{}: short payload at offset {}", self.path.display(), row.offset))?;
        Ok(buf)
    }
}

/// What produces a unit's bytes in an output archive.
#[derive(Debug, Clone)]
pub enum Payload {
    /// Copy `stored` bytes verbatim from source archive `src`, payload offset.
    Copy { src: usize, offset: u32 },
    /// Already-compressed blob written as-is (regenerated catalog).
    Generated(Vec<u8>),
}

/// One output file-table entry plus how to materialize its payload.
#[derive(Debug)]
pub struct Unit {
    pub name: Vec<u8>,
    pub stored: u32,
    pub raw: u32,
    pub payload: Payload,
}

/// Where an output payload's bytes come from (for verification).
#[derive(Debug, Clone, Copy)]
pub enum PayloadLoc {
    /// Verbatim copy of source archive `src`, payload at `src_offset`.
    Copy { src: usize, src_offset: u32 },
    /// Regenerated blob (filtered catalog).
    Generated,
}

/// A materialized output payload: location in the file, origin, and the
/// SHA-256 of the bytes as written (verification re-reads and compares).
#[derive(Debug, Clone)]
pub struct PayloadOut {
    pub offset: u32,
    pub stored: u32,
    pub loc: PayloadLoc,
    pub sha256: [u8; 32],
}

/// Result of a successful archive write.
pub struct WrittenArchive {
    pub path: PathBuf,
    pub bytes: u64,
    pub entries: Vec<(Vec<u8>, Row)>,
    pub unique_payloads: usize,
    /// Each materialized payload: output offset, origin, written-bytes hash.
    pub payload_map: Vec<PayloadOut>,
}

/// Write one GRF v2 archive from units.
///
/// Units sharing `(src, offset)` are written once and their table rows point at
/// the same payload offset (the source pack deduplicates palette aliases this
/// way). Writes go to `<out>.grf.partial` and are renamed on success.
/// `on_unit` receives (unit index, stored bytes) after each unit is written.
pub fn write_archive(
    out_path: &Path,
    header_template: &[u8; HEADER],
    units: &[Unit],
    src_files: &mut [File],
    cancel: &AtomicBool,
    on_unit: &mut dyn FnMut(usize, u64),
) -> Result<WrittenArchive> {
    let partial = out_path.with_extension("grf.partial");
    let mut f = File::create(&partial)
        .with_context(|| format!("creating {}", partial.display()))?;
    f.write_all(header_template)?;

    // (src, offset) -> (stored, output offset). Reuse is only safe when the
    // expected stored size agrees; a disagreement means the plan is broken.
    let mut dedup: HashMap<(usize, u32), (u32, u32)> = HashMap::new();
    let mut payload_map: Vec<PayloadOut> = Vec::new();
    let mut rows: Vec<(Vec<u8>, Row)> = Vec::with_capacity(units.len());
    let mut unique_payloads = 0usize;
    for (i, unit) in units.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            drop(f);
            let _ = std::fs::remove_file(&partial);
            bail!("build cancelled");
        }
        let new_offset = match &unit.payload {
            Payload::Copy { src, offset } => {
                let key = (*src, *offset);
                match dedup.get(&key) {
                    // Payload already materialized in this archive. Reuse is
                    // only valid when the expected stored size agrees.
                    Some(&(stored, off)) if stored == unit.stored => off,
                    Some(&(stored, _)) => bail!(
                        "unit {i}: source payload at offset {offset} has inconsistent stored sizes ({stored} vs {})",
                        unit.stored
                    ),
                    None => {
                        let sfile = src_files
                            .get_mut(*src)
                            .with_context(|| format!("unit {i}: missing source handle {src}"))?;
                        sfile.seek(SeekFrom::Start(HEADER as u64 + u64::from(*offset)))?;
                        let mut buf = vec![0u8; unit.stored as usize];
                        sfile.read_exact(&mut buf)?;
                        let sha = sha256_digest(&buf);
                        // Offset BEFORE writing: the payload starts here.
                        let off = (f.stream_position()? - HEADER as u64) as u32;
                        f.write_all(&buf)?;
                        dedup.insert(key, (unit.stored, off));
                        unique_payloads += 1;
                        payload_map.push(PayloadOut {
                            offset: off,
                            stored: unit.stored,
                            loc: PayloadLoc::Copy {
                                src: *src,
                                src_offset: *offset,
                            },
                            sha256: sha,
                        });
                        off
                    }
                }
            }
            Payload::Generated(bytes) => {
                let sha = sha256_digest(bytes);
                let len = bytes.len() as u32;
                // Offset BEFORE writing: the payload starts here.
                let off = (f.stream_position()? - HEADER as u64) as u32;
                f.write_all(bytes)?;
                payload_map.push(PayloadOut {
                    offset: off,
                    stored: len,
                    loc: PayloadLoc::Generated,
                    sha256: sha,
                });
                off
            }
        };
        rows.push((
            unit.name.clone(),
            Row {
                stored: unit.stored,
                dup: unit.stored,
                raw: unit.raw,
                flag: 1,
                offset: new_offset,
            },
        ));
        on_unit(i, u64::from(unit.stored));
    }

    // File table: name \0 + <IIIBI> per entry, zlib level 6 (matches Python packer).
    let mut table: Vec<u8> = Vec::new();
    for (name, row) in &rows {
        table.extend_from_slice(name);
        table.push(0);
        table.extend_from_slice(&row.stored.to_le_bytes());
        table.extend_from_slice(&row.dup.to_le_bytes());
        table.extend_from_slice(&row.raw.to_le_bytes());
        table.push(row.flag);
        table.extend_from_slice(&row.offset.to_le_bytes());
    }
    let comp = deflate(&table, 6)?;
    let table_offset = (f.stream_position()? - HEADER as u64) as u32;
    f.write_all(&(comp.len() as u32).to_le_bytes())?;
    f.write_all(&(table.len() as u32).to_le_bytes())?;
    f.write_all(&comp)?;

    // Patch header: table offset, seed 0, count = entries + 7 (version stays 0x200).
    f.seek(SeekFrom::Start(30))?;
    f.write_all(&table_offset.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    f.write_all(&((rows.len() + 7) as u32).to_le_bytes())?;
    f.flush()?;
    f.sync_all()?;
    drop(f);

    // Budget check mirrors the Python packer: stay HEADROOM under the u32
    // limit so the file table always fits.
    if std::fs::metadata(&partial)?.len() >= LIMIT - HEADROOM {
        let _ = std::fs::remove_file(&partial);
        bail!(
            "{}: archive exceeds the GRF v2 u32 address space",
            partial.display()
        );
    }
    std::fs::rename(&partial, out_path)
        .with_context(|| format!("renaming {} -> {}", partial.display(), out_path.display()))?;
    let bytes = std::fs::metadata(out_path)?.len();
    Ok(WrittenArchive {
        path: out_path.to_path_buf(),
        bytes,
        entries: rows,
        unique_payloads,
        payload_map,
    })
}

/// SHA-256 hex digest of a file, streaming.
pub fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(data))
}

/// Raw 32-byte SHA-256 digest (for payload verification records).
pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).into()
}

pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}