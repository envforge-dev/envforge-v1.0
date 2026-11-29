//! Bounded deterministic backtracking for exact versions and comma-separated ranges.
use super::{
    directory, parse_requirements, platform, read_regular, version_ok, Requirements, Result,
};
use std::{collections::BTreeMap, fs, path::Path};

type Version = [u32; 3];
type Constraints = BTreeMap<String, Vec<String>>;

fn version(s: &str) -> Option<Version> {
    if !version_ok(s) {
        return None;
    }
    let mut v = s.split('.').map(|p| p.parse::<u32>().ok());
    Some([v.next()??, v.next()??, v.next()??])
}

fn clause(s: &str) -> Option<(&str, Version)> {
    for op in [">=", "<=", ">", "<", "="] {
        if let Some(v) = s.strip_prefix(op) {
            return Some((op, version(v)?));
        }
    }
    Some(("=", version(s)?))
}

pub fn constraint_ok(s: &str) -> bool {
    s.len() <= 128 && (s == "*" || s.split(',').all(|p| clause(p).is_some()))
}

fn accepts(spec: &str, candidate: Version) -> bool {
    spec == "*"
        || spec.split(',').all(|part| match clause(part) {
            Some((">=", v)) => candidate >= v,
            Some(("<=", v)) => candidate <= v,
            Some((">", v)) => candidate > v,
            Some(("<", v)) => candidate < v,
            Some(("=", v)) => candidate == v,
            _ => false,
        })
}

struct Search<'a> {
    target: &'a Path,
    pins: Option<&'a Requirements>,
    budget: usize,
    conflict: Option<String>,
    oversized_branch: bool,
}

impl Search<'_> {
    fn candidates(&self, name: &str, specs: &[String]) -> Result<Vec<(Version, String)>> {
        let family = self.target.join(name);
        match fs::symlink_metadata(&family) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
            Ok(meta) if !meta.is_dir() || !crate::local::plain(&meta) => {
                return Err(format!("not a real directory: {}", family.display()).into())
            }
            Ok(_) => (),
        }
        if let Some(pins) = self.pins {
            let Some(label) = pins.get(name) else {
                return Ok(Vec::new());
            };
            let v = version(label).ok_or("invalid locked package version")?;
            if !specs.iter().all(|s| accepts(s, v)) {
                return Ok(Vec::new());
            }
            let path = family.join(label);
            return match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
                Err(e) => Err(e.into()),
                Ok(meta) if !meta.is_dir() || !crate::local::plain(&meta) => {
                    Err(format!("not a real directory: {}", path.display()).into())
                }
                Ok(_) => Ok(vec![(v, label.clone())]),
            };
        }
        let mut candidates = Vec::new();
        for (index, entry) in fs::read_dir(&family)?.enumerate() {
            if index >= 16384 {
                return Err(format!("too many registry entries for {name}").into());
            }
            let entry = entry?;
            let Ok(label) = entry.file_name().into_string() else {
                continue;
            };
            let Some(v) = version(&label) else { continue };
            if specs.iter().all(|s| accepts(s, v)) {
                directory(&entry.path())?;
                candidates.push((v, label));
                if candidates.len() > 1024 {
                    return Err(format!("too many matching versions of {name}").into());
                }
            }
        }
        candidates.sort_unstable_by(|a, b| b.cmp(a));
        Ok(candidates)
    }

    fn resolve(
        &mut self,
        constraints: &mut Constraints,
        selected: &mut Requirements,
    ) -> Result<bool> {
        if self.budget == 0 {
            return Err("resolver limit exceeded (10000 search steps)".into());
        }
        self.budget -= 1;
        if constraints.len() > crate::MAX_REQUIREMENTS {
            self.oversized_branch = true;
            return Ok(false);
        }
        for (name, specs) in constraints.iter() {
            if let Some(label) = selected.get(name) {
                let v = version(label).ok_or("invalid selected version")?;
                if !specs.iter().all(|s| accepts(s, v)) {
                    self.conflict.get_or_insert_with(|| {
                        format!("{name}={label} fails requirements {}", specs.join(", "))
                    });
                    return Ok(false);
                }
            }
        }
        let Some((name, specs)) = constraints.iter().find(|(n, _)| !selected.contains_key(*n))
        else {
            return Ok(true);
        };
        let candidates = self.candidates(name, specs)?;
        if candidates.is_empty() {
            self.conflict.get_or_insert_with(|| {
                format!(
                    "no available version of {name} satisfies {}",
                    specs.join(", ")
                )
            });
            return Ok(false);
        }
        let name = name.clone();
        let family = self.target.join(&name);
        for (_, label) in candidates {
            let file = family.join(&label).join("deps.txt");
            let data = String::from_utf8(read_regular(&file)?)?;
            let deps = parse_requirements(&data)
                .map_err(|error| format!("invalid dependencies for {name}={label}: {error}"))?;
            for (dependency, spec) in &deps {
                constraints
                    .entry(dependency.clone())
                    .or_default()
                    .push(spec.clone());
            }
            selected.insert(name.clone(), label);
            if self.resolve(constraints, selected)? {
                return Ok(true);
            }
            selected.remove(&name);
            for dependency in deps.keys() {
                if let std::collections::btree_map::Entry::Occupied(mut entry) =
                    constraints.entry(dependency.clone())
                {
                    entry.get_mut().pop();
                    if entry.get().is_empty() {
                        entry.remove();
                    }
                }
            }
        }
        Ok(false)
    }
}

pub fn solve(
    root: &Path,
    roots: &Requirements,
    pins: Option<&Requirements>,
) -> Result<Requirements> {
    if roots.is_empty() {
        return Ok(Requirements::new());
    }
    let registry = root.join("registry");
    directory(&registry)?;
    let target = registry.join(platform());
    directory(&target)?;
    let mut constraints = roots
        .iter()
        .map(|(n, s)| (n.clone(), vec![s.clone()]))
        .collect();
    let mut selected = Requirements::new();
    let mut search = Search {
        target: &target,
        pins,
        budget: 10_000,
        conflict: None,
        oversized_branch: false,
    };
    if search.resolve(&mut constraints, &mut selected)? {
        Ok(selected)
    } else if search.oversized_branch {
        Err("resolver limit exceeded (128 packages); no solution found within the limit".into())
    } else {
        let reason = search
            .conflict
            .as_deref()
            .unwrap_or("unsatisfied requirements");
        Err(format!("no compatible package versions in registry: {reason}").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_numeric_ranges() {
        assert!(accepts(">=1.2.0,<2.0.0", [1, 10, 0]));
        assert!(!accepts(">=1.2.0,<2.0.0", [2, 0, 0]));
        assert!(accepts("*", [3, 0, 0]));
        assert!(!constraint_ok(">=1.2"));
    }
}
