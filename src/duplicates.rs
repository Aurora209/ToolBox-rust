//! Read-only duplicate detection by exact byte comparison; no external dependencies.
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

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

/// Compares full file contents in bounded chunks, never treating size/name alone as proof.
fn identical(a: &Path, b: &Path) -> io::Result<bool> {
    let af = File::open(a)?;
    let bf = File::open(b)?;
    let am = af.metadata()?;
    let bm = bf.metadata()?;
    if am.len() != bm.len() { return Ok(false); }
    let mut left = BufReader::new(af);
    let mut right = BufReader::new(bf);
    let mut a_buf = vec![0u8; 128 * 1024];
    let mut b_buf = vec![0u8; 128 * 1024];
    let mut remaining = am.len();
    let mut equal = true;
    while remaining > 0 {
        let count = remaining.min(a_buf.len() as u64) as usize;
        left.read_exact(&mut a_buf[..count])?;
        right.read_exact(&mut b_buf[..count])?;
        if a_buf[..count] != b_buf[..count] { equal = false; break; }
        remaining -= count as u64;
    }
    // Detect ordinary edits while scanning. Results are a snapshot, not a filesystem lock.
    let after_a = fs::metadata(a)?;
    let after_b = fs::metadata(b)?;
    if after_a.len() != am.len() || after_b.len() != bm.len()
        || after_a.modified()? != am.modified()? || after_b.modified()? != bm.modified()? {
        return Err(io::Error::new(io::ErrorKind::Other, "文件在检测期间发生变化"));
    }
    Ok(equal)
}

/// Return an existing identical file, or an explicit error if verification was incomplete.
pub fn find_existing(root: &Path, source: &Path) -> Result<Option<PathBuf>, String> {
    let len = fs::metadata(source).map_err(|e| e.to_string())?.len();
    let (sizes, errors) = inventory(root);
    let mut first_error = errors.into_iter().next();
    if let Some(paths) = sizes.get(&len) {
        for path in paths {
            match identical(source, path) {
                Ok(true) => return Ok(Some(path.clone())),
                Ok(false) => {},
                Err(error) => {
                    if first_error.is_none() { first_error = Some(format!("{}: {}", path.display(), error)); }
                }
            }
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(None),
    }
}

pub fn scan(root: &Path) -> ScanReport {
    let (sizes, errors) = inventory(root);
    let mut report = ScanReport { errors, ..Default::default() };
    for (size, paths) in sizes {
        report.scanned += paths.len();
        if paths.len() < 2 { continue; }
        let mut groups: Vec<Vec<PathBuf>> = Vec::new();
        for path in paths {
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
        let report = scan(&root);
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
    fn missing_root_is_reported_not_treated_as_no_duplicates() {
        let dir = std::env::temp_dir().join(format!("toolbox-missing-dupes-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        assert!(!scan(&dir).errors.is_empty());
    }
}
