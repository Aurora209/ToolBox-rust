//! BLAKE3 candidate grouping, SQLite cache, and exact byte verification.
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::Digest;

#[derive(Debug)]
pub struct DuplicateGroup {
    pub size: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub struct ScanReport {
    pub scanned: usize,
    pub groups: Vec<DuplicateGroup>,
    pub errors: Vec<String>,
    pub cache_hits: usize,
    pub hashed: usize,
    pub cache_warning: Option<String>,
}


const CHUNK: usize = 128 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: std::time::SystemTime,
    created: Option<std::time::SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

fn stamp(meta: &fs::Metadata) -> io::Result<Stamp> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    Ok(Stamp {
        size: meta.len(),
        modified: meta.modified()?,
        created: meta.created().ok(),
        #[cfg(unix)]
        identity: (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()),
    })
}

fn path_stamp(path: &Path) -> io::Result<Stamp> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "不是普通文件"));
    }
    stamp(&meta)
}

fn changed() -> io::Error {
    io::Error::new(io::ErrorKind::Other, "文件在检测期间发生变化，请重试")
}

// Canonical path as lossless bytes; no lossy conversion or case folding.
fn cache_key(path: &Path) -> io::Result<Vec<u8>> {
    let canonical = path.canonicalize()?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        Ok(canonical.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect())
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(canonical.as_os_str().as_bytes().to_vec())
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(canonical.to_string_lossy().as_bytes().to_vec())
    }
}

fn stamp_key(s: &Stamp) -> String {
    // SystemTime Debug preserves subsecond precision; cache is disposable and versioned.
    format!("{:?}", s)
}

#[derive(Default)]
struct Cache {
    conn: Option<Connection>,
    hits: usize,
    hashed: usize,
    warning: Option<String>,
}

impl Cache {
    fn open(root: &Path) -> Self {
        let mut cache = Self::default();
        if !root.is_dir() {
            return cache;
        }
        let Some(parent) = root.parent() else { return cache; };
        let result = (|| -> rusqlite::Result<Connection> {
            let conn = Connection::open(parent.join("toolbox_index.db"))?;
            conn.busy_timeout(std::time::Duration::from_millis(800))?;
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS fingerprints_v1 (
                    path BLOB PRIMARY KEY NOT NULL,
                    stamp TEXT NOT NULL,
                    digest TEXT NOT NULL
                );"
            )?;
            Ok(conn)
        })();
        match result {
            Ok(conn) => cache.conn = Some(conn),
            Err(error) => cache.disable(error),
        }
        cache
    }

    fn disable(&mut self, error: impl std::fmt::Display) {
        self.conn = None;
        if self.warning.is_none() {
            self.warning = Some(format!("指纹缓存不可用，已回退实时计算：{}", error));
        }
    }

    fn fingerprint(&mut self, path: &Path, force: bool) -> io::Result<String> {
        let before = path_stamp(path)?;
        let key = cache_key(path)?;
        let stamp_text = stamp_key(&before);
        if !force {
            let lookup = self.conn.as_ref().map(|conn| {
                conn.query_row(
                    "SELECT digest FROM fingerprints_v1 WHERE path=?1 AND stamp=?2",
                    params![&key, &stamp_text], |row| row.get::<_, String>(0),
                ).optional()
            });
            match lookup {
                Some(Ok(Some(value))) if value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) => {
                    if path_stamp(path)? != before { return Err(changed()); }
                    self.hits += 1;
                    return Ok(value);
                }
                Some(Err(error)) => self.disable(error),
                _ => {}
            }
        }
        let digest = fresh_blake3(path, &before)?;
        self.hashed += 1;
        let write = self.conn.as_ref().map(|conn| {
            conn.execute(
                "INSERT INTO fingerprints_v1(path,stamp,digest) VALUES(?1,?2,?3)
                 ON CONFLICT(path) DO UPDATE SET stamp=excluded.stamp,digest=excluded.digest",
                params![&key, &stamp_text, &digest],
            )
        });
        if let Some(Err(error)) = write { self.disable(error); }
        Ok(digest)
    }
}

// Hash from an open handle and check that both handle and path remained stable.
fn stream_file(path: &Path, before: &Stamp, mut consume: impl FnMut(&[u8])) -> io::Result<()> {
    let file = File::open(path)?;
    if stamp(&file.metadata()?)? != *before { return Err(changed()); }
    let mut reader = BufReader::new(file);
    let mut buf = vec![0u8; CHUNK];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 { break; }
        total += n as u64;
        if total > before.size { return Err(changed()); }
        consume(&buf[..n]);
    }
    if total != before.size || stamp(&reader.get_ref().metadata()?)? != *before || path_stamp(path)? != *before {
        return Err(changed());
    }
    Ok(())
}

fn fresh_blake3(path: &Path, before: &Stamp) -> io::Result<String> {
    let mut hasher = blake3::Hasher::new();
    stream_file(path, before, |bytes| { hasher.update(bytes); })?;
    Ok(hasher.finalize().to_hex().to_string())
}

#[derive(Debug)]
pub struct Checksums {
    pub size: u64,
    pub blake3: String,
    pub sha256: String,
    pub md5: String,
}

/// Explicit user action only. Always read the file, never trust cached verification values.
pub fn checksums(path: &Path) -> io::Result<Checksums> {
    let before = path_stamp(path)?;
    let mut b3 = blake3::Hasher::new();
    let mut sha = sha2::Sha256::new();
    let mut md5 = md5::Md5::new();
    stream_file(path, &before, |bytes| {
        b3.update(bytes);
        sha.update(bytes);
        md5.update(bytes);
    })?;
    Ok(Checksums {
        size: before.size,
        blake3: b3.finalize().to_hex().to_string(),
        sha256: format!("{:x}", sha.finalize()),
        md5: format!("{:x}", md5.finalize()),
    })
}

fn inventory(root: &Path) -> (BTreeMap<u64, Vec<PathBuf>>, Vec<String>) {
    let mut sizes: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    let mut errors = Vec::new();
    for item in walkdir::WalkDir::new(root).follow_links(false) {
        let entry = match item {
            Ok(entry) => entry,
            Err(error) => { errors.push(error.to_string()); continue; }
        };
        if !entry.file_type().is_file() { continue; }
        let ext = entry.path().extension().and_then(|e| e.to_str()).unwrap_or("");
        if !crate::model::is_supported_ext(&format!(".{}", ext)) { continue; }
        match entry.metadata() {
            Ok(metadata) => sizes.entry(metadata.len()).or_default().push(entry.into_path()),
            Err(error) => errors.push(error.to_string()),
        }
    }
    for paths in sizes.values_mut() { paths.sort(); }
    (sizes, errors)
}

/// Full byte comparison is the final authority, never the hash alone.
fn identical(a: &Path, b: &Path) -> io::Result<bool> {
    let am = path_stamp(a)?;
    let bm = path_stamp(b)?;
    if am.size != bm.size { return Ok(false); }
    let af = File::open(a)?;
    let bf = File::open(b)?;
    if stamp(&af.metadata()?)? != am || stamp(&bf.metadata()?)? != bm { return Err(changed()); }
    let mut left = BufReader::new(af);
    let mut right = BufReader::new(bf);
    let mut a_buf = vec![0u8; CHUNK];
    let mut b_buf = vec![0u8; CHUNK];
    let mut remaining = am.size;
    let mut equal = true;
    while remaining > 0 {
        let count = remaining.min(CHUNK as u64) as usize;
        left.read_exact(&mut a_buf[..count])?;
        right.read_exact(&mut b_buf[..count])?;
        if a_buf[..count] != b_buf[..count] { equal = false; break; }
        remaining -= count as u64;
    }
    if stamp(&left.get_ref().metadata()?)? != am || stamp(&right.get_ref().metadata()?)? != bm
        || path_stamp(a)? != am || path_stamp(b)? != bm { return Err(changed()); }
    Ok(equal)
}

/// Import checks use a fresh source fingerprint and cached library candidates.
/// If a comparison fails, return an explicit error rather than pretending the import is safe.
pub fn find_existing(root: &Path, source: &Path) -> Result<Option<PathBuf>, String> {
    let before = path_stamp(source).map_err(|e| e.to_string())?;
    let (sizes, errors) = inventory(root);
    let mut first_error = errors.into_iter().next();
    if let Some(paths) = sizes.get(&before.size) {
        let source_hash = fresh_blake3(source, &before).map_err(|e| e.to_string())?;
        let mut cache = Cache::open(root);
        for path in paths {
            match cache.fingerprint(path, false) {
                Ok(hash) if hash == source_hash => match identical(source, path) {
                    Ok(true) => {
                        if path_stamp(source).map_err(|e| e.to_string())? != before {
                            return Err(changed().to_string());
                        }
                        return Ok(Some(path.clone()));
                    }
                    Ok(false) => {},
                    Err(error) => { if first_error.is_none() { first_error = Some(format!("{}: {}", path.display(), error)); } }
                },
                Ok(_) => {},
                Err(error) => { if first_error.is_none() { first_error = Some(format!("{}: {}", path.display(), error)); } }
            }
        }
    }
    if path_stamp(source).map_err(|e| e.to_string())? != before { return Err(changed().to_string()); }
    match first_error {
        Some(error) => Err(error),
        None => Ok(None),
    }
}

pub fn scan(root: &Path, force: bool) -> ScanReport {
    let (sizes, errors) = inventory(root);
    let mut report = ScanReport { errors, ..Default::default() };
    let mut cache = Cache::open(root);
    for (size, paths) in sizes {
        report.scanned += paths.len();
        if paths.len() < 2 { continue; }
        let mut by_hash: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for path in paths {
            match cache.fingerprint(&path, force) {
                Ok(hash) => by_hash.entry(hash).or_default().push(path),
                Err(error) => report.errors.push(format!("{}: {}", path.display(), error)),
            }
        }
        for (_, candidates) in by_hash {
            if candidates.len() < 2 { continue; }
            let mut groups: Vec<Vec<PathBuf>> = Vec::new();
            for path in candidates {
                let mut matched = None;
                for (i, group) in groups.iter().enumerate() {
                    match identical(&path, &group[0]) {
                        Ok(true) => { matched = Some(i); break; },
                        Ok(false) => {},
                        Err(error) => report.errors.push(format!("{} / {}: {}", path.display(), group[0].display(), error)),
                    }
                }
                if let Some(i) = matched { groups[i].push(path); }
                else { groups.push(vec![path]); }
            }
            report.groups.extend(groups.into_iter().filter(|g| g.len() > 1)
                .map(|paths| DuplicateGroup { size, paths }));
        }
    }
    report.cache_hits = cache.hits;
    report.hashed = cache.hashed;
    report.cache_warning = cache.warning;
    report.groups.sort_by(|a,b| b.size.cmp(&a.size).then_with(|| a.paths.cmp(&b.paths)));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_renamed_cross_category_duplicates_not_equal_size_different_contents() {
        let dir = std::env::temp_dir().join(format!("toolbox-dupes-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = dir.join("Storage");
        fs::create_dir_all(root.join("A")).unwrap();
        fs::create_dir_all(root.join("B")).unwrap();
        let a = root.join("A/tool.zip");
        let b = root.join("B/renamed.zip");
        let c = root.join("B/tool.zip");
        let source = dir.join("incoming.zip");
        fs::write(&a, b"abc").unwrap();
        fs::write(&b, b"abc").unwrap();
        fs::write(&c, b"xyz").unwrap();
        fs::write(&source, b"abc").unwrap();
        let report = scan(&root, false);
        assert!(report.errors.is_empty());
        assert_eq!(report.scanned, 3);
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].paths.len(), 2);
        assert!(!report.groups[0].paths.contains(&c));
        assert!(find_existing(&root, &source).unwrap().is_some());
        fs::write(&source, b"new").unwrap();
        assert!(find_existing(&root, &source).unwrap().is_none());
        assert_eq!(fs::read(&a).unwrap(), b"abc");
        assert_eq!(fs::read(&source).unwrap(), b"new");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cache_reopens_and_force_scan_recomputes() {
        let dir = std::env::temp_dir().join(format!("toolbox-cache-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = dir.join("Storage");
        fs::create_dir_all(&root).unwrap();
        let a = root.join("a.zip");
        let b = root.join("b.zip");
        fs::write(&a, b"abc").unwrap();
        fs::write(&b, b"abc").unwrap();
        let first = scan(&root, false);
        assert!(first.cache_warning.is_none());
        assert_eq!(first.hashed, 2);
        let second = scan(&root, false);
        assert_eq!(second.cache_hits, 2);
        assert_eq!(second.groups.len(), 1);
        fs::write(&b, b"xyz").unwrap();
        let forced = scan(&root, true);
        assert_eq!(forced.hashed, 2);
        assert_eq!(forced.cache_hits, 0);
        assert!(forced.groups.is_empty());
        // Even a deliberately incorrect cached digest cannot prove duplication.
        let conn = Connection::open(dir.join("toolbox_index.db")).unwrap();
        let hash = fresh_blake3(&a, &path_stamp(&a).unwrap()).unwrap();
        conn.execute("UPDATE fingerprints_v1 SET digest=?1 WHERE path=?2",
            params![hash, cache_key(&b).unwrap()]).unwrap();
        drop(conn);
        let forged = scan(&root, false);
        assert!(forged.groups.is_empty());
        let verified = checksums(&a).unwrap();
        assert_eq!(verified.blake3, "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
        assert_eq!(verified.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(verified.md5, "900150983cd24fb0d6963f7d28e17f72");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unreadable_cache_falls_back_without_replacing_it() {
        let dir = std::env::temp_dir().join(format!("toolbox-bad-cache-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = dir.join("Storage");
        fs::create_dir_all(&root).unwrap();
        let db = dir.join("toolbox_index.db");
        fs::write(&db, b"not a sqlite database").unwrap();
        fs::write(root.join("a.zip"), b"abc").unwrap();
        fs::write(root.join("b.zip"), b"abc").unwrap();
        let report = scan(&root, false);
        assert!(report.cache_warning.is_some());
        assert_eq!(report.groups.len(), 1);
        assert_eq!(fs::read(&db).unwrap(), b"not a sqlite database");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_root_is_reported_not_treated_as_no_duplicates() {
        let dir = std::env::temp_dir().join(format!("toolbox-missing-dupes-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        assert!(!scan(&dir, false).errors.is_empty());
    }
}
