//! Bounded portable regular-file runtime trees.
use super::{directory, file_ok, reserved, Result};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub const MAX_FILES: usize = 8192;
const MAX_TREE_ENTRIES: usize = MAX_FILES * 2;
const AREAS: [&str; 4] = ["bin", "lib", "share", "include"];

pub fn valid(path: &str) -> bool {
    if path.len() > 240 {
        return false;
    }
    let Some((area, relative)) = path.split_once('/') else {
        return false;
    };
    if !AREAS.contains(&area) {
        return false;
    }
    if area == "bin" {
        return file_ok(relative);
    }
    relative.split('/').enumerate().all(|(depth, s)| {
        depth < 15
            && !s.is_empty()
            && s.len() <= 100
            && !s.starts_with('.')
            && !s.ends_with('.')
            && !reserved(s)
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    })
}

#[derive(Default)]
pub struct Layout {
    nodes: BTreeMap<String, (String, bool)>,
    entries: usize,
}
impl Layout {
    pub fn add(&mut self, path: &str) -> Result<()> {
        if !valid(path) {
            return Err(format!("invalid payload path: {path}").into());
        }
        let area_end = path.find('/').expect("validated payload path has an area");
        for i in path
            .match_indices('/')
            .map(|(i, _)| i)
            .chain(std::iter::once(path.len()))
        {
            let prefix = &path[..i];
            let is_file = i == path.len();
            let folded = prefix.to_ascii_lowercase();
            if let Some((previous, was_file)) = self.nodes.get(&folded) {
                if previous != prefix || *was_file || is_file {
                    return Err(
                        format!("payload collision: {path} conflicts with {previous}").into(),
                    );
                }
            } else {
                // The top-level areas themselves are excluded from walk's count.
                if i != area_end {
                    self.entries += 1;
                    if self.entries > MAX_TREE_ENTRIES {
                        return Err("too many runtime tree entries".into());
                    }
                }
                self.nodes.insert(folded, (prefix.into(), is_file));
            }
        }
        Ok(())
    }
}

fn walk(
    dir: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, PathBuf>,
    layout: &mut Layout,
    visited: &mut usize,
) -> Result<()> {
    directory(dir)?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        *visited += 1;
        if *visited > MAX_TREE_ENTRIES {
            return Err("too many runtime tree entries".into());
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF8 payload name")?;
        let key = format!("{prefix}/{name}");
        if !valid(&key) {
            return Err(format!("invalid runtime path: {key}").into());
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if prefix == "bin" {
                return Err("nested bin directories unsupported".into());
            }
            walk(&entry.path(), &key, files, layout, visited)?;
        } else if kind.is_file() {
            layout.add(&key)?;
            files.insert(key, entry.path());
            if files.len() > MAX_FILES {
                return Err("too many runtime files".into());
            }
        } else {
            return Err("symlink or special runtime file refused".into());
        }
    }
    Ok(())
}

pub fn collect(root: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut files = BTreeMap::new();
    let mut layout = Layout::default();
    let mut visited = 0;
    for area in AREAS {
        let dir = root.join(area);
        match fs::symlink_metadata(&dir) {
            Ok(_) => walk(&dir, area, &mut files, &mut layout, &mut visited)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && area != "bin" => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implicit_archive_directories_count_towards_the_tree_limit() {
        let mut layout = Layout::default();
        for entry in 0..MAX_TREE_ENTRIES / 2 {
            layout.add(&format!("share/d{entry}/file")).unwrap();
        }
        assert!(layout.add("share/extra/file").is_err());
    }

    #[test]
    fn portable_layout_rejects_path_aliases() {
        for s in [
            "lib/../escape",
            "lib/COn.txt",
            "lib/dir\\escape",
            "lib/a.",
            "bin/sub/x",
            "/lib/x",
            "other/x",
        ] {
            assert!(!valid(s), "{s}");
        }
        let mut layout = Layout::default();
        layout.add("lib/python3.12/__init__.py").unwrap();
        assert!(layout.add("lib/Python3.12/other.py").is_err());
        let mut layout = Layout::default();
        layout.add("lib/item").unwrap();
        assert!(layout.add("lib/item/nested").is_err());
    }
}
