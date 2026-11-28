mod payload;
mod capsule;
mod catalog;
mod bundle;
mod solver;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Requirements = BTreeMap<String, String>;
const MANIFEST: &str = "envforge.toml";
const LOCK: &str = "envforge.lock";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn platform() -> String { format!("{}-{}", env::consts::OS, env::consts::ARCH) }

fn name_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 80 && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
        && !reserved(s)
}

fn reserved(s: &str) -> bool {
    let stem = s.split('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit())
}

fn version_ok(s: &str) -> bool {
    s.len() <= 64 && s.split('.').count() == 3
        && s.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())
            && (p.len() == 1 || !p.starts_with('0')) && p.parse::<u32>().is_ok())
}

fn file_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && s.as_bytes()[0].is_ascii_alphanumeric()
        && !s.ends_with('.') && !reserved(s)
        && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_.".contains(&c))
}

fn requirement(s: &str) -> Result<(String, String)> {
    let (name, version) = s.split_once('=').ok_or("expected name=version or name=range")?;
    if !name_ok(name) || !solver::constraint_ok(version) {
        return Err("invalid package name or version constraint".into());
    }
    Ok((name.into(), version.into()))
}

fn read_regular(path: &Path) -> Result<Vec<u8>> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(format!("not a regular file: {}", path.display()).into());
    }
    Ok(fs::read(path)?)
}

fn directory(path: &Path) -> Result<()> {
    if !fs::symlink_metadata(path)?.file_type().is_dir() {
        return Err(format!("not a real directory: {}", path.display()).into());
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> Result<()> {
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => directory(path),
        Err(e) => Err(e.into()),
    }
}

fn parse_requirements(text: &str) -> Result<Requirements> {
    let mut result = Requirements::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let (n, v) = requirement(line)?;
        if result.insert(n, v).is_some() { return Err("duplicate dependency".into()); }
    }
    Ok(result)
}

fn manifest_text(reqs: &Requirements) -> String {
    let mut s = String::from("[dependencies]\n");
    for (n, v) in reqs { s.push_str(&format!("{n} = \"{v}\"\n")); }
    s
}

// Deliberately narrow TOML subset: one dependencies table, quoted exact versions.
fn read_manifest(root: &Path) -> Result<Requirements> {
    let data = String::from_utf8(read_regular(&root.join(MANIFEST))?)?;
    let mut lines = data.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("[dependencies]") { return Err("expected [dependencies] table".into()); }
    let mut normalized = String::new();
    for line in lines {
        let (n, v) = line.split_once('=').ok_or("invalid manifest line")?;
        let v = v.trim().strip_prefix('"').and_then(|v| v.strip_suffix('"')).ok_or("expected quoted exact version")?;
        normalized.push_str(&format!("{}={}\n", n.trim(), v));
    }
    parse_requirements(&normalized)
}

fn nonce() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed))
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    // Existing links are not valid project metadata.
    match fs::symlink_metadata(path) {
        Ok(m) if !m.file_type().is_file() => return Err("refusing to replace non-regular metadata".into()),
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let temp = path.with_extension(format!("tmp-{}", nonce()));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let written = file.write_all(data).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = written.and_then(|_| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(e.into());
    }
    Ok(())
}

// SHA-256 authenticates bytes only against a trusted expected digest.
fn checksum(path: &Path) -> Result<String> {
    if !fs::symlink_metadata(path)?.file_type().is_file() { return Err("non-regular payload".into()); }
    let mut file = fs::File::open(path)?;
    let mut buffer = [0u8; 65536];
    let mut hash = Sha256::new();
    let mut size = 0u64;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 { break; }
        size += n as u64;
        hash.update(&buffer[..n]);
    }
    Ok(format!("{size}:{:x}", hash.finalize()))
}

#[derive(Debug)]
struct Payload { source: PathBuf, fingerprint: String }
struct Plan { packages: Requirements, files: BTreeMap<String, Payload>, roots: Requirements, metadata: Requirements }

impl Plan {
    fn resolve(root: &Path, roots: Requirements, pins: Option<&Requirements>) -> Result<Self> {
        let mut plan = Self { packages: BTreeMap::new(), files: BTreeMap::new(), roots, metadata: BTreeMap::new() };
        let target = root.join("registry").join(platform());
        plan.packages = solver::solve(root, &plan.roots, pins)?;
        let mut layout = payload::Layout::default();
        for (name, version) in &plan.packages {
            let package = target.join(name).join(version);
            let deps = checksum(&package.join("deps.txt"))?;
            plan.metadata.insert(name.clone(), deps);
            for (filename, source) in payload::collect(&package)? {
                layout.add(&filename)?;
                let fingerprint = checksum(&source)?;
                plan.files.insert(filename, Payload { source, fingerprint });
                if plan.files.len() > payload::MAX_FILES { return Err("too many environment files".into()); }
            }
        }
        Ok(plan)
    }

    fn lock_text(&self) -> String {
        let mut s = format!("envforge-lock-v2 {}\n", platform());
        for (n, v) in &self.roots { s.push_str(&format!("root {n} {v}\n")); }
        for (n, v) in &self.packages { s.push_str(&format!("package {n} {v}\n")); }
        for (n, hash) in &self.metadata { s.push_str(&format!("metadata {n} {hash}\n")); }
        for (n, p) in &self.files {
            let label = n.strip_prefix("bin/").unwrap_or(n);
            s.push_str(&format!("file {label} {}\n", p.fingerprint));
        }
        s
    }
}

fn locked_plan(root: &Path) -> Result<Plan> {
    let bytes = read_regular(&root.join(LOCK))?;
    let text = std::str::from_utf8(&bytes)?;
    let mut pins = Requirements::new();
    for line in text.lines().filter(|l| l.starts_with("package ")) {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if fields.len() != 3 || !name_ok(fields[1]) || !version_ok(fields[2])
            || pins.insert(fields[1].into(), fields[2].into()).is_some() {
            return Err("invalid locked package".into());
        }
    }
    let plan = Plan::resolve(root, read_manifest(root)?, Some(&pins))?;
    if bytes != plan.lock_text().as_bytes() {
        return Err("stale lock or changed registry; review and run envforge lock explicitly".into());
    }
    Ok(plan)
}

fn environment(root: &Path, plan: &Plan) -> PathBuf {
    let hash = Sha256::digest(plan.lock_text().as_bytes());
    root.join(".envforge").join(format!("env-{hash:x}"))
}

fn verify_environment(path: &Path, plan: &Plan) -> Result<()> {
    directory(path)?;
    if read_regular(&path.join(LOCK))? != plan.lock_text().as_bytes() {
        return Err("installed lock mismatch".into());
    }
    let files = payload::collect(path)?;
    if files.len() != plan.files.len() { return Err("installed payload missing or unexpected".into()); }
    for (name, path) in files {
        let expected = plan.files.get(&name).ok_or("unexpected installed payload")?;
        if checksum(&path)? != expected.fingerprint { return Err("installed payload changed".into()); }
    }
    Ok(())
}

fn install(root: &Path, plan: &Plan) -> Result<PathBuf> {
    let store = root.join(".envforge");
    ensure_directory(&store)?;
    let dest = environment(root, plan);
    if fs::symlink_metadata(&dest).is_ok() {
        verify_environment(&dest, plan)?;
        return Ok(dest);
    }
    let stage = store.join(format!("stage-{}", nonce()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        let bin = stage.join("bin");
        fs::create_dir(&bin)?;
        for (name, payload) in &plan.files {
            let target = stage.join(name);
            fs::create_dir_all(target.parent().ok_or("missing payload parent")?)?;
            fs::copy(&payload.source, &target)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&target, fs::Permissions::from_mode(if name.starts_with("bin/") { 0o755 } else { 0o644 }))?;
            }
        }
        fs::write(stage.join(LOCK), plan.lock_text())?;
        verify_environment(&stage, plan)?;
        fs::rename(&stage, &dest)?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&stage); }
    result?;
    Ok(dest)
}

fn detect(root: &Path) {
    for (file, label) in [(MANIFEST, "EnvForge"), ("pyproject.toml", "Python"),
        ("requirements.txt", "Python requirements"), ("Cargo.toml", "Rust"),
        ("package.json", "Node.js"), ("composer.json", "PHP"),
        ("pubspec.yaml", "Dart/Flutter"), ("Dockerfile", "Docker"), ("go.mod", "Go")] {
        if root.join(file).is_file() { println!("{label}"); }
    }
}

fn text_arg(arg: &OsString) -> Result<&str> { Ok(arg.to_str().ok_or("expected UTF-8 argument")?) }


fn infer_entry(root: &Path) -> Result<Vec<OsString>> {
    let mut candidates = Vec::new();
    for (program, entry) in [("python","app.py"), ("python","main.py"), ("node","index.js"), ("node","app.js")] {
        if fs::symlink_metadata(root.join(entry)).map(|m| m.file_type().is_file()).unwrap_or(false) {
            candidates.push(vec![OsString::from(program), OsString::from(entry)]);
        }
    }
    if candidates.len() != 1 { return Err("no unique conventional entry point; use envforge start <program> [args...]".into()); }
    Ok(candidates.remove(0))
}
fn executable_name(plan: &Plan, arg: &OsString) -> Result<String> {
    let name = text_arg(arg)?;
    if !file_ok(name) { return Err("expected a simple installed executable name".into()); }
    let mut filename = name.to_owned();
    if cfg!(windows) && !filename.ends_with(".exe") { filename.push_str(".exe"); }
    if !plan.files.contains_key(&format!("bin/{filename}")) { return Err("executable not present in locked environment".into()); }
    Ok(filename)
}
fn launch(root: &Path, plan: &Plan, args: &[OsString]) -> Result<u8> {
    let filename = executable_name(plan, &args[0])?;
    let dest = environment(root, plan);
    directory(&root.join(".envforge"))?;
    verify_environment(&dest, plan)?;
    let bin = dest.join("bin");
    let program = bin.join(&filename);
    let mut paths = vec![bin];
    if let Some(path) = env::var_os("PATH") { paths.extend(env::split_paths(&path)); }
    let mut cmd = Command::new(program);
    cmd.args(&args[1..]).current_dir(root).env("PATH", env::join_paths(paths)?);
    if plan.packages.contains_key("python") && (filename == "python" || filename == "python.exe" || filename == "python3") {
        cmd.env("PYTHONHOME", &dest).env_remove("PYTHONPATH")
            .env("PYTHONNOUSERSITE", "1").env("PYTHONDONTWRITEBYTECODE", "1");
    }
    let status = cmd.status()?;
    Ok(status.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1))
}

fn execute(root: &Path, action: &str, args: &[OsString]) -> Result<u8> {
    match action {
        "help" | "--help" | "-h" if args.is_empty() => {
            println!("EnvForge {VERSION}\nCommands: init, detect, plan, doctor, add name=version, remove name, lock, install, start [program args...], repair, capsule-export <file>, capsule-restore <file> <sha256> <new-directory>, pack <name=version> <output>, import <name=version> <bundle> <sha256>, fetch <name=version> <https-url> <sha256>, fetch-signed <catalog> <signature> <public-key> <name=version>, fetch-signed-many <catalog> <signature> <public-key> <name=version>..., run <program> [args...], exec <program> [args...]");
        }
        "--version" if args.is_empty() => println!("envforge {VERSION}"),
        "detect" if args.is_empty() => detect(root),
        "init" if args.is_empty() => {
            let mut file = OpenOptions::new().write(true).create_new(true).open(root.join(MANIFEST))?;
            file.write_all(manifest_text(&Requirements::new()).as_bytes())?;
            file.sync_all()?;
        }
        "add" if !args.is_empty() => {
            let mut reqs = read_manifest(root)?;
            for arg in args {
                let (name, version) = requirement(text_arg(arg)?)?;
                reqs.insert(name, version);
            }
            Plan::resolve(root, reqs.clone(), None)?;
            atomic_write(&root.join(MANIFEST), manifest_text(&reqs).as_bytes())?;
            println!("Manifest updated. Run envforge lock, then envforge install.");
        }
        "remove" if !args.is_empty() => {
            let mut reqs = read_manifest(root)?;
            for arg in args {
                let name = text_arg(arg)?;
                if reqs.remove(name).is_none() { return Err(format!("not a direct dependency: {name}").into()); }
            }
            atomic_write(&root.join(MANIFEST), manifest_text(&reqs).as_bytes())?;
            println!("Manifest updated. Run envforge lock, then envforge install.");
        }
        "plan" if args.is_empty() => {
            let plan = Plan::resolve(root, read_manifest(root)?, None)?;
            print!("{}", plan.lock_text());
        }
        "lock" if args.is_empty() => {
            let plan = Plan::resolve(root, read_manifest(root)?, None)?;
            atomic_write(&root.join(LOCK), plan.lock_text().as_bytes())?;
        }
        "doctor" if args.is_empty() => {
            let plan = locked_plan(root)?;
            directory(&root.join(".envforge"))?;
            verify_environment(&environment(root, &plan), &plan)?;
            println!("Environment matches manifest, lock and local registry.");
        }
        "capsule-export" if args.len() == 1 => {
            capsule::export(root, Path::new(&args[0]))?;
        }
        "capsule-restore" if args.len() == 3 => {
            capsule::restore(Path::new(&args[0]), text_arg(&args[1])?, Path::new(&args[2]))?;
        }
        "pack" if args.len() == 2 => {
            bundle::pack(root, text_arg(&args[0])?, Path::new(&args[1]))?;
        }
        "import" if args.len() == 3 => {
            bundle::import(root, text_arg(&args[0])?, Path::new(&args[1]), text_arg(&args[2])?)?;
        }
        "fetch" if args.len() == 3 => {
            bundle::fetch(root, text_arg(&args[0])?, text_arg(&args[1])?, text_arg(&args[2])?)?;
        }
        "fetch-signed" if args.len() == 4 => {
            catalog::fetch_signed(root, Path::new(&args[0]), Path::new(&args[1]),
                Path::new(&args[2]), text_arg(&args[3])?)?;
        }
        "fetch-signed-many" if args.len() >= 4 => {
            let specs = args[3..].iter().map(text_arg).collect::<Result<Vec<_>>>()?;
            catalog::fetch_signed_many(root, Path::new(&args[0]), Path::new(&args[1]),
                Path::new(&args[2]), &specs)?;
        }
        "repair" if args.is_empty() => {
            let plan = locked_plan(root)?;
            let store = root.join(".envforge");
            ensure_directory(&store)?;
            let dest = environment(root, &plan);
            if fs::symlink_metadata(&dest).is_ok() && verify_environment(&dest, &plan).is_err() {
                directory(&dest)?;
                let quarantine = store.join(format!("quarantine-{}", nonce()));
                fs::rename(&dest, &quarantine)?;
                if let Err(e) = install(root, &plan) {
                    if !dest.exists() { fs::rename(&quarantine, &dest)?; }
                    return Err(e);
                }
                println!("Corrupted environment retained at {}", quarantine.display());
            } else {
                install(root, &plan)?;
            }
        }
        "install" if args.is_empty() => {
            let plan = locked_plan(root)?;
            println!("Installed {}", install(root, &plan)?.display());
        }
        "start" => {
            let command = if args.is_empty() { infer_entry(root)? } else { args.to_vec() };
            let plan = locked_plan(root)?;
            executable_name(&plan, &command[0])?;
            install(root, &plan)?;
            return launch(root, &plan, &command);
        }
        "run" | "exec" if !args.is_empty() => {
            let plan = locked_plan(root)?;
            return launch(root, &plan, args);
        }
        _ => return Err("invalid command; use envforge help".into()),
    }
    Ok(0)
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let action = args.next().unwrap_or_else(|| "help".into());
    let args: Vec<_> = args.collect();
    let result = (|| execute(&env::current_dir()?, text_arg(&action)?, &args))();
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => { eprintln!("EnvForge: {e}"); ExitCode::FAILURE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_names_versions_and_paths() {
        assert!(requirement("python=3.12.0").is_ok());
        for input in ["../python=3.12.0", "python=3.12", "con=1.0.0", "x=01.0.0"] {
            assert!(requirement(input).is_err(), "{input}");
        }
        for name in ["../tool", "con.exe", "tool.", "tool:bad", "TOOL"] { assert!(!file_ok(name)); }
    }
    #[test]
    fn rejects_duplicate_requirements() {
        assert!(parse_requirements("a=1.0.0\na=2.0.0\n").is_err());
    }
    #[test]
    fn canonical_manifest_is_sorted() {
        let reqs = parse_requirements("z=1.0.0\na=2.0.0\n").unwrap();
        assert_eq!(manifest_text(&reqs), "[dependencies]\na = \"2.0.0\"\nz = \"1.0.0\"\n");
    }
}
