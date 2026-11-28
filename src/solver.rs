//! Bounded deterministic backtracking for exact versions and comma-separated ranges.
use super::{directory, parse_requirements, platform, read_regular, version_ok, Requirements, Result};
use std::{collections::BTreeMap, fs, path::Path};

type Version = [u32; 3];
type Constraints = BTreeMap<String, Vec<String>>;

fn version(s: &str) -> Option<Version> {
    if !version_ok(s) { return None; }
    let mut v = s.split('.').map(|p| p.parse::<u32>().ok());
    Some([v.next()??, v.next()??, v.next()??])
}

fn clause(s: &str) -> Option<(&str, Version)> {
    for op in [">=", "<=", ">", "<", "="] {
        if let Some(v) = s.strip_prefix(op) { return Some((op, version(v)?)); }
    }
    Some(("=", version(s)?))
}

pub fn constraint_ok(s: &str) -> bool {
    s.len() <= 128 && (s == "*" || s.split(',').all(|p| clause(p).is_some()))
}

fn accepts(spec: &str, candidate: Version) -> bool {
    spec == "*" || spec.split(',').all(|part| {
        match clause(part) {
            Some((">=", v)) => candidate >= v,
            Some(("<=", v)) => candidate <= v,
            Some((">", v)) => candidate > v,
            Some(("<", v)) => candidate < v,
            Some(("=", v)) => candidate == v,
            _ => false,
        }
    })
}

fn search(target: &Path, constraints: Constraints, selected: Requirements,
          pins: Option<&Requirements>, budget: &mut usize) -> Result<Option<Requirements>> {
    if constraints.len() > 128 || *budget == 0 { return Err("resolver limit exceeded".into()); }
    *budget -= 1;
    for (n, specs) in &constraints {
        if let Some(v) = selected.get(n) {
            let v = version(v).ok_or("invalid selected version")?;
            if !specs.iter().all(|s| accepts(s, v)) { return Ok(None); }
        }
    }
    let Some((name, specs)) = constraints.iter().find(|(n, _)| !selected.contains_key(*n)) else {
        return Ok(Some(selected));
    };
    let family = target.join(name);
    match fs::symlink_metadata(&family) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(_) => directory(&family)?,
    }
    let mut candidates = Vec::new();
    for entry in fs::read_dir(&family)? {
        let entry = entry?;
        let Ok(label) = entry.file_name().into_string() else { continue };
        let Some(v) = version(&label) else { continue };
        if specs.iter().all(|s| accepts(s, v))
            && pins.map_or(true, |p| p.get(name) == Some(&label)) {
            directory(&entry.path())?;
            candidates.push((v, label));
            if candidates.len() > 1024 { return Err("too many matching versions".into()); }
        }
    }
    candidates.sort_by(|a,b| b.cmp(a));
    for (_, label) in candidates {
        let mut next_constraints = constraints.clone();
        let mut next_selected = selected.clone();
        let deps = String::from_utf8(read_regular(&family.join(&label).join("deps.txt"))?)?;
        for (n, s) in parse_requirements(&deps)? { next_constraints.entry(n).or_default().push(s); }
        next_selected.insert(name.clone(), label);
        if let Some(solution) = search(target, next_constraints, next_selected, pins, budget)? {
            return Ok(Some(solution));
        }
    }
    Ok(None)
}

pub fn solve(root: &Path, roots: &Requirements, pins: Option<&Requirements>) -> Result<Requirements> {
    if roots.is_empty() { return Ok(Requirements::new()); }
    let registry = root.join("registry");
    directory(&registry)?;
    let target = registry.join(platform());
    directory(&target)?;
    let constraints = roots.iter().map(|(n,s)| (n.clone(), vec![s.clone()])).collect();
    search(&target, constraints, Requirements::new(), pins, &mut 10_000)?
        .ok_or_else(|| "no compatible package versions in registry".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_numeric_ranges() {
        assert!(accepts(">=1.2.0,<2.0.0", [1,10,0]));
        assert!(!accepts(">=1.2.0,<2.0.0", [2,0,0]));
        assert!(accepts("*", [3,0,0]));
        assert!(!constraint_ok(">=1.2"));
    }
}
