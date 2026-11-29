use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = env::temp_dir().join(format!(
                "envforge-native-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test fixture: {e}"),
            }
        }
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_envforge"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn ok(&self, args: &[&str]) -> Output {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        o
    }
    fn package(&self, name: &str, version: &str, deps: &str) -> PathBuf {
        let p = self
            .0
            .join("registry")
            .join(format!("{}-{}", env::consts::OS, env::consts::ARCH))
            .join(name)
            .join(version);
        fs::create_dir_all(p.join("bin")).unwrap();
        fs::write(p.join("deps.txt"), deps).unwrap();
        p
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn tool_name() -> &'static str {
    if cfg!(windows) {
        "demo.exe"
    } else {
        "demo"
    }
}
fn copy_binary(p: &Path) {
    fs::copy(
        env!("CARGO_BIN_EXE_envforge"),
        p.join("bin").join(tool_name()),
    )
    .unwrap();
}

#[test]
fn native_lifecycle() {
    let f = Fixture::new();
    f.ok(&["init"]);
    assert!(!f.run(&["init"]).status.success());
    let p = f.package("demo", "1.0.0", "base=1.0.0\n");
    f.package("base", "1.0.0", "");
    copy_binary(&p);
    f.ok(&["add", "demo=1.0.0"]);
    assert!(!f.0.join("envforge.lock").exists());
    let plan = f.ok(&["plan"]);
    assert!(String::from_utf8_lossy(&plan.stdout).contains("package base 1.0.0"));
    assert!(!f.0.join(".envforge").exists());
    f.ok(&["lock"]);
    let lock = fs::read(f.0.join("envforge.lock")).unwrap();
    f.ok(&["install"]);
    f.ok(&["doctor"]);
    let out = f.ok(&["exec", "demo", "--version"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("envforge 0.1.0"));
    assert!(!f.run(&["exec", "demo", "not-a-command"]).status.success());
    assert!(!f.run(&["exec", "../demo"]).status.success());
    f.ok(&["install"]);
    assert_eq!(fs::read(f.0.join("envforge.lock")).unwrap(), lock);
    f.ok(&["remove", "demo"]);
    assert!(!f.run(&["install"]).status.success());
    assert!(!f.run(&["exec", "demo", "--version"]).status.success());
    assert_eq!(fs::read(f.0.join("envforge.lock")).unwrap(), lock);
    f.ok(&["lock"]);
    f.ok(&["install"]);
    f.ok(&["doctor"]);
}

#[test]
fn rejects_conflicts_and_collisions_before_mutation() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.package("base", "1.0.0", "");
    f.package("base", "2.0.0", "");
    f.package("a", "1.0.0", "base=1.0.0");
    f.package("b", "1.0.0", "base=2.0.0");
    let original = fs::read(f.0.join("envforge.toml")).unwrap();
    let conflict = f.run(&["add", "a=1.0.0", "b=1.0.0"]);
    assert!(!conflict.status.success());
    let message = String::from_utf8_lossy(&conflict.stderr);
    assert!(
        message.contains("no available version of base satisfies 1.0.0, 2.0.0"),
        "{message}"
    );
    assert_eq!(fs::read(f.0.join("envforge.toml")).unwrap(), original);
    let a = f.package("a", "1.0.0", "");
    let b = f.package("b", "1.0.0", "");
    copy_binary(&a);
    copy_binary(&b);
    assert!(!f.run(&["add", "a=1.0.0", "b=1.0.0"]).status.success());
    assert_eq!(fs::read(f.0.join("envforge.toml")).unwrap(), original);
}

#[test]
fn workspace_lock_blocks_conflicting_processes() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(f.0.join(".envforge-workspace.lock"))
        .unwrap();
    lock.lock_shared().unwrap();
    f.ok(&["plan"]);
    let blocked = f.run(&["lock"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("another EnvForge operation"));
    assert!(!f.0.join("envforge.lock").exists());
    drop(lock);
    f.ok(&["lock"]);
    f.ok(&["install"]);
    f.ok(&["doctor"]);
}

#[test]
fn refuses_registry_and_installed_drift() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let p = f.package("demo", "1.0.0", "");
    copy_binary(&p);
    f.ok(&["add", "demo=1.0.0"]);
    f.ok(&["lock"]);
    f.ok(&["install"]);
    let generation = fs::read_dir(f.0.join(".envforge"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(generation.join("bin").join(tool_name()), b"changed").unwrap();
    assert!(!f.run(&["doctor"]).status.success());
    assert!(!f.run(&["exec", "demo", "--version"]).status.success());
    fs::write(p.join("bin").join(tool_name()), b"changed source").unwrap();
    assert!(!f.run(&["install"]).status.success());
}

#[test]
fn ranges_backtrack_and_locked_selection_stays_stable() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.package("base", "1.0.0", "");
    f.package("base", "2.0.0", "");
    f.package("a", "1.0.0", "base=1.0.0");
    f.package("a", "2.0.0", "base=2.0.0");
    f.package("b", "1.0.0", "base=1.0.0");
    f.ok(&["add", "a=*", "b=1.0.0"]);
    f.ok(&["lock"]);
    let lock = fs::read_to_string(f.0.join("envforge.lock")).unwrap();
    assert!(lock.contains("package a 1.0.0"));
    f.package("a", "3.0.0", "base=1.0.0");
    f.ok(&["install"]);
    f.ok(&["doctor"]);
    assert_eq!(fs::read_to_string(f.0.join("envforge.lock")).unwrap(), lock);
    f.ok(&["lock"]);
    assert!(fs::read_to_string(f.0.join("envforge.lock"))
        .unwrap()
        .contains("package a 3.0.0"));
}

#[test]
fn resolver_tries_a_smaller_closure_after_an_oversized_candidate() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let mut deps = String::new();
    for i in 0..128 {
        deps.push_str(&format!("dependency-{i}=1.0.0\n"));
    }
    f.package("demo", "2.0.0", &deps);
    f.package("demo", "1.0.0", "");
    f.ok(&["add", "demo=*"]);
    let lock = f.ok(&["plan"]);
    assert!(String::from_utf8(lock.stdout)
        .unwrap()
        .contains("package demo 1.0.0\n"));
}

#[cfg(unix)]
#[test]
fn doctor_detects_installed_permission_drift_and_repair_restores_it() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    f.ok(&["init"]);
    copy_binary(&f.package("demo", "1.0.0", ""));
    f.ok(&["add", "demo=1.0.0"]);
    f.ok(&["lock"]);
    f.ok(&["install"]);
    let generation = fs::read_dir(f.0.join(".envforge"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let executable = generation.join("bin").join(tool_name());
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o644)).unwrap();
    let result = f.run(&["doctor"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("payload permissions changed"));
    f.ok(&["repair"]);
    f.ok(&["doctor"]);
}

#[test]
fn import_refuses_dependency_metadata_larger_than_the_runtime_can_read() {
    use sha2::{Digest, Sha256};
    let f = Fixture::new();
    let platform = format!("{}-{}", env::consts::OS, env::consts::ARCH);
    let len = 4 * 1024 * 1024 + 1;
    let mut archive =
        format!("ENVFORGE-BUNDLE-1\n{platform} demo 1.0.0\ndeps.txt {len}\n").into_bytes();
    archive.resize(archive.len() + len, b'\n');
    archive.push(b'\n');
    fs::write(f.0.join("large.efpkg"), &archive).unwrap();
    let digest = format!("{:x}", Sha256::digest(&archive));
    let result = f.run(&["import", "demo=1.0.0", "large.efpkg", &digest]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("metadata exceeds 4 MiB"));
    assert!(!f.0.join("registry").exists());
}

#[test]
fn reads_existing_flat_lock_and_bundle_formats() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let platform = format!("{}-{}", env::consts::OS, env::consts::ARCH);
    let archive = f.0.join("legacy.efpkg");
    let archive_data = format!("ENVFORGE-BUNDLE-1\n{platform} demo 1.0.0\ndeps.txt 0\n\n");
    fs::write(&archive, &archive_data).unwrap();
    use sha2::{Digest, Sha256};
    let digest = format!("{:x}", Sha256::digest(archive_data));
    f.ok(&["import", "demo=1.0.0", archive.to_str().unwrap(), &digest]);
    f.ok(&["add", "demo=1.0.0"]);
    let lock = format!(
        "envforge-lock-v2 {platform}\nroot demo 1.0.0\npackage demo 1.0.0\nmetadata demo 0:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n"
    );
    let lock_path = f.0.join("envforge.lock");
    fs::write(&lock_path, &lock).unwrap();
    f.ok(&["install"]);
    f.ok(&["doctor"]);
    assert_eq!(fs::read_to_string(lock_path).unwrap(), lock);
}

#[test]
fn bundle_roundtrip_and_explicit_repair() {
    let producer = Fixture::new();
    let package = producer.package("demo", "1.0.0", "");
    copy_binary(&package);
    let archive = producer.0.join("demo.efpkg");
    let packed = producer.ok(&["pack", "demo=1.0.0", archive.to_str().unwrap()]);
    let hash = String::from_utf8(packed.stdout).unwrap().trim().to_owned();
    assert_eq!(hash.len(), 64);
    let consumer = Fixture::new();
    consumer.ok(&["init"]);
    assert!(!consumer
        .run(&[
            "import",
            "demo=1.0.0",
            archive.to_str().unwrap(),
            &"0".repeat(64)
        ])
        .status
        .success());
    assert!(!consumer.0.join("registry").exists());
    consumer.ok(&["import", "demo=1.0.0", archive.to_str().unwrap(), &hash]);
    consumer.ok(&["import", "demo=1.0.0", archive.to_str().unwrap(), &hash]);
    consumer.ok(&["add", "demo=1.0.0"]);
    consumer.ok(&["lock"]);
    let lock = fs::read(consumer.0.join("envforge.lock")).unwrap();
    consumer.ok(&["install"]);
    let generation = fs::read_dir(consumer.0.join(".envforge"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(generation.join("bin").join(tool_name()), b"corrupt").unwrap();
    assert!(!consumer.run(&["doctor"]).status.success());
    consumer.ok(&["repair"]);
    consumer.ok(&["doctor"]);
    consumer.ok(&["exec", "demo", "--version"]);
    assert_eq!(fs::read(consumer.0.join("envforge.lock")).unwrap(), lock);
}

#[test]
fn cached_fetch_works_offline_and_checks_digest() {
    let producer = Fixture::new();
    copy_binary(&producer.package("demo", "1.0.0", ""));
    let archive = producer.0.join("demo.efpkg");
    let hash = String::from_utf8(
        producer
            .ok(&["pack", "demo=1.0.0", archive.to_str().unwrap()])
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();
    let f = Fixture::new();
    let cache = f.0.join(".envforge").join("cache");
    fs::create_dir_all(&cache).unwrap();
    let cached = cache.join(format!("{hash}.efpkg"));
    fs::copy(&archive, &cached).unwrap();
    f.ok(&[
        "fetch",
        "demo=1.0.0",
        "https://example.invalid/demo.efpkg",
        &hash,
    ]);
    fs::write(&cached, b"corrupt").unwrap();
    assert!(!f
        .run(&[
            "fetch",
            "demo=1.0.0",
            "https://example.invalid/demo.efpkg",
            &hash
        ])
        .status
        .success());
    assert!(!f
        .run(&[
            "fetch",
            "demo=1.0.0",
            "http://example.invalid/demo.efpkg",
            &hash
        ])
        .status
        .success());
}

#[test]
fn capsule_is_reproducible_private_and_restores_offline() {
    let producer = Fixture::new();
    producer.ok(&["init"]);
    producer.package("base", "1.0.0", "");
    copy_binary(&producer.package("demo", "1.0.0", "base=1.0.0"));
    producer.ok(&["add", "demo=1.0.0"]);
    producer.ok(&["lock"]);
    fs::write(producer.0.join(".env"), "SECRET=must-not-appear").unwrap();
    fs::write(producer.0.join("app.js"), "private-source").unwrap();
    let archive = producer.0.join("one.efcap");
    let other = producer.0.join("two.efcap");
    let hash = String::from_utf8(
        producer
            .ok(&["capsule-export", archive.to_str().unwrap()])
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();
    assert_eq!(hash.len(), 64);
    assert_eq!(
        String::from_utf8(
            producer
                .ok(&["capsule-export", other.to_str().unwrap()])
                .stdout
        )
        .unwrap()
        .trim(),
        hash
    );
    let bytes = fs::read(&archive).unwrap();
    assert_eq!(bytes, fs::read(&other).unwrap());
    assert!(!bytes
        .windows(b"must-not-appear".len())
        .any(|w| w == b"must-not-appear"));
    assert!(!bytes
        .windows(b"private-source".len())
        .any(|w| w == b"private-source"));
    let receiver = Fixture::new();
    let dest = receiver.0.join("restored");
    assert!(!receiver
        .run(&[
            "capsule-restore",
            archive.to_str().unwrap(),
            &"0".repeat(64),
            dest.to_str().unwrap()
        ])
        .status
        .success());
    assert!(!dest.exists());
    receiver.ok(&[
        "capsule-restore",
        archive.to_str().unwrap(),
        &hash,
        dest.to_str().unwrap(),
    ]);
    assert!(!dest.join(".env").exists());
    assert!(!dest.join("app.js").exists());
    assert_eq!(
        fs::read(dest.join("envforge.lock")).unwrap(),
        fs::read(producer.0.join("envforge.lock")).unwrap()
    );
    let exec = Command::new(env!("CARGO_BIN_EXE_envforge"))
        .current_dir(&dest)
        .args(["exec", "demo", "--version"])
        .output()
        .unwrap();
    assert!(exec.status.success());
    assert!(String::from_utf8_lossy(&exec.stdout).contains("envforge 0.1.0"));
    assert!(!receiver
        .run(&[
            "capsule-restore",
            archive.to_str().unwrap(),
            &hash,
            dest.to_str().unwrap()
        ])
        .status
        .success());
}

#[test]
fn nested_runtime_roundtrip_and_start() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let p = f.package("demo", "1.0.0", "");
    copy_binary(&p);
    fs::create_dir_all(p.join("lib/runtime")).unwrap();
    fs::write(p.join("lib/runtime/__init__.py"), b"hello").unwrap();
    f.ok(&["add", "demo=1.0.0"]);
    f.ok(&["lock"]);
    let lock = fs::read(f.0.join("envforge.lock")).unwrap();
    assert!(String::from_utf8_lossy(&lock).contains("lib/runtime/__init__.py"));
    f.ok(&["start", "demo", "--version"]);
    let archive = f.0.join("runtime.efpkg");
    let hash = String::from_utf8(
        f.ok(&["pack", "demo=1.0.0", archive.to_str().unwrap()])
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();
    let other = Fixture::new();
    other.ok(&["init"]);
    other.ok(&["import", "demo=1.0.0", archive.to_str().unwrap(), &hash]);
    other.ok(&["add", "demo=1.0.0"]);
    other.ok(&["lock"]);
    assert_eq!(fs::read(other.0.join("envforge.lock")).unwrap(), lock);
    other.ok(&["start", "demo", "--version"]);
    let generation = fs::read_dir(other.0.join(".envforge"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(generation.join("lib/runtime/__init__.py"), b"tampered").unwrap();
    assert!(!other.run(&["start", "demo", "--version"]).status.success());
    assert_eq!(fs::read(other.0.join("envforge.lock")).unwrap(), lock);
    other.ok(&["repair"]);
    other.ok(&["doctor"]);
}

#[test]
fn ambiguous_start_and_missing_lock_are_safe() {
    let f = Fixture::new();
    f.ok(&["init"]);
    fs::write(f.0.join("app.py"), "raise Exception()").unwrap();
    fs::write(f.0.join("index.js"), "throw Error()").unwrap();
    assert!(!f.run(&["start"]).status.success());
    assert!(!f.0.join(".envforge").exists());
    fs::remove_file(f.0.join("index.js")).unwrap();
    assert!(!f.run(&["start"]).status.success());
    assert!(!f.0.join("envforge.lock").exists());
}
