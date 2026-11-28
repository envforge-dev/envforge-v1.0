use std::{env, fs, path::PathBuf, process::Command, time::{SystemTime, UNIX_EPOCH}};

struct Workspace(PathBuf);
impl Drop for Workspace {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn real_pixi_workflow() {
    if env::var_os("ENVFORGE_TEST_PIXI").is_none() {
        eprintln!("Skipping external Pixi test; set ENVFORGE_TEST_PIXI=1 to enable.");
        return;
    }
    let root = Workspace(env::temp_dir().join(format!(
        "envforge-integration-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
    )));
    fs::create_dir(&root.0).unwrap();
    let forge = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_envforge")).current_dir(&root.0).args(args).output().unwrap()
    };
    let assert_ok = |output: std::process::Output| {
        assert!(output.status.success(), "stdout: {}\nstderr: {}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    };
    assert_ok(forge(&["plan"]));
    assert!(!root.0.join("pixi.toml").exists());
    assert_ok(forge(&["init"]));
    if root.0.join("pixi.lock").exists() { fs::remove_file(root.0.join("pixi.lock")).unwrap(); }
    assert!(!forge(&["install"]).status.success());
    assert_ok(forge(&["add", "python=3.12"]));
    let lock = root.0.join("pixi.lock");
    let before = fs::read(&lock).unwrap();
    assert_ok(forge(&["doctor"]));
    assert_ok(forge(&["install"]));
    assert_ok(forge(&["run", "python", "--version"]));
    let output = forge(&["exec", "python", "-c", "import sys; print(sys.argv[1])", "hello world"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(String::from_utf8_lossy(&output.stdout).contains("hello world"));
    assert_eq!(forge(&["exec", "python", "-c", "import sys; sys.exit(7)"]).status.code(), Some(7));
    assert_eq!(fs::read(&lock).unwrap(), before);
    let manifest = root.0.join("pixi.toml");
    let original = fs::read_to_string(&manifest).unwrap();
    // Require an incompatible Python version without updating the lock.
    let changed = original.replace("3.12", "3.11");
    assert_ne!(changed, original);
    fs::write(&manifest, changed).unwrap();
    assert!(!forge(&["install"]).status.success());
    assert_eq!(fs::read(&lock).unwrap(), before);
    fs::write(&manifest, original).unwrap();
    assert_ok(forge(&["lock"]));
    assert_ok(forge(&["remove", "python"]));
    let after = fs::read_to_string(&manifest).unwrap();
    assert!(!after.lines().any(|line| line.trim_start().starts_with("python =")));
}
