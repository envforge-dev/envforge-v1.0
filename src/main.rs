use std::{
    env,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn detect(root: &Path) -> Vec<&'static str> {
    let markers = [
        ("pixi.toml", "Pixi"),
        ("pyproject.toml", "Python"),
        ("requirements.txt", "Python requirements"),
        ("Cargo.toml", "Rust"),
        ("package.json", "Node.js"),
        ("composer.json", "PHP"),
        ("pubspec.yaml", "Dart/Flutter"),
        ("Dockerfile", "Docker"),
        ("compose.yaml", "Docker Compose"),
        ("docker-compose.yml", "Docker Compose"),
        ("go.mod", "Go"),
    ];
    markers.iter().filter_map(|(file, name)| root.join(file).is_file().then_some(*name)).collect()
}

#[derive(Debug)]
struct Workspace {
    root: PathBuf,
    manifest: bool,
    lock: bool,
}

impl Workspace {
    fn inspect(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            manifest: root.join("pixi.toml").is_file(),
            lock: root.join("pixi.lock").is_file(),
        }
    }

    fn require_locked(&self) -> Result<(), &'static str> {
        if !self.manifest {
            return Err("No pixi.toml in current directory. Change to the workspace root or initialize one.");
        }
        if !self.lock {
            return Err("No pixi.lock in current directory. Create it with envforge lock or envforge add before locked execution.");
        }
        Ok(())
    }

    fn print_plan(&self) {
        println!("Backend: Pixi (native)");
        println!("Manifest: {}", if self.manifest { "present" } else { "missing" });
        println!("Lock file: {}", if self.lock { "present" } else { "missing" });
        let detected = detect(&self.root);
        println!("Detected: {}", if detected.is_empty() { "none".into() } else { detected.join(", ") });
        match self.require_locked() {
            Ok(()) => println!("Next: envforge install (Pixi will validate lock freshness)"),
            Err(message) => println!("Blocked: {message}"),
        }
        println!("Plan only: no files changed or commands executed.");
    }
}

fn help() {
    println!("EnvForge {VERSION}\nUsage: envforge <detect|plan|doctor|init|add|remove|lock|install|run|exec|help>\n  detect        Identify project manifests in current directory\n  plan          Show read-only environment readiness and next step\n  doctor        Check workspace and Pixi availability\n  init          Initialize a new Pixi workspace\n  add <spec>...  Add Conda dependencies (updates lock)\n  remove <name>...  Remove Conda dependencies (updates lock)\n  lock          Resolve and update lock without installing\n  install       Install using existing Pixi lock (no updates)\n  run <task> [args...]   Run a trusted Pixi task\n  exec <program> [args...]  Run an executable without task resolution");
}

fn pixi_args(action: &str, args: &[OsString], workspace: &Workspace) -> Result<Vec<OsString>, &'static str> {
    match action {
        "init" if args.is_empty() => {
            if workspace.root.join("pixi.toml").exists() || workspace.root.join("pyproject.toml").exists() {
                return Err("A project manifest already exists. Initialize or migrate it explicitly with Pixi.");
            }
            Ok(vec!["init".into(), ".".into()])
        }
        "add" | "remove" | "lock" => {
            if !workspace.manifest {
                return Err("No pixi.toml in current directory. Initialize a workspace first.");
            }
            if (action == "lock" && !args.is_empty()) || (action != "lock" && (args.is_empty() || args.iter().any(|a| a.is_empty() || a.to_string_lossy().starts_with('-')))) {
                return Err("Provide package specifications or names, not flags; use envforge help");
            }
            let mut result = vec![action.into(), "--manifest-path".into(), workspace.root.join("pixi.toml").into_os_string()];
            if action != "lock" {
                result.push("--".into());
                result.extend_from_slice(args);
            }
            Ok(result)
        }
        "install" | "run" | "exec" => {
            if (action == "install" && !args.is_empty()) ||
                (action != "install" && (args.is_empty() || args[0].is_empty() || args[0].to_string_lossy().starts_with('-'))) {
                return Err("Invalid command arguments; use envforge help");
            }
            workspace.require_locked()?;
            let mut result = vec![
                if action == "install" { "install".into() } else { "run".into() },
                "--locked".into(),
                "--manifest-path".into(),
                workspace.root.join("pixi.toml").into_os_string(),
            ];
            if action == "exec" {
                result.push("--executable".into());
            }
            if action != "install" {
                result.push("--".into());
                result.extend_from_slice(args);
            }
            Ok(result)
        }
        _ => Err("Invalid command arguments; use envforge help"),
    }
}

fn execute(action: &str, args: &[OsString]) -> io::Result<u8> {
    match action {
        "detect" if args.is_empty() => {
            let found = detect(&env::current_dir()?);
            if found.is_empty() { println!("No supported project manifest found."); }
            for item in found { println!("{item}"); }
            Ok(0)
        }
        "plan" if args.is_empty() => {
            Workspace::inspect(&env::current_dir()?).print_plan();
            Ok(0)
        }
        "doctor" if args.is_empty() => {
            let workspace = Workspace::inspect(&env::current_dir()?);
            workspace.print_plan();
            let pixi = Command::new("pixi").arg("--version").output();
            let available = matches!(pixi, Ok(ref output) if output.status.success());
            if available {
                println!("Pixi: available");
            } else {
                eprintln!("Pixi unavailable. Install from https://pixi.sh/ and check PATH.");
            }
            Ok(if available && workspace.require_locked().is_ok() { 0 } else { 1 })
        }
        "help" | "--help" | "-h" if args.is_empty() => { help(); Ok(0) }
        "--version" if args.is_empty() => { println!("envforge {VERSION}"); Ok(0) }
        "init" | "add" | "remove" | "lock" | "install" | "run" | "exec" => {
            let workspace = Workspace::inspect(&env::current_dir()?);
            let command = match pixi_args(action, args, &workspace) {
                Ok(command) => command,
                Err(message) => { eprintln!("{message}"); return Ok(2); }
            };
            let status = Command::new("pixi").current_dir(&workspace.root).args(command).status()?;
            Ok(status.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1))
        }
        _ => { eprintln!("Unknown command or arguments."); help(); Ok(2) }
    }
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let action = args.next().unwrap_or_else(|| "help".into());
    let rest: Vec<_> = args.collect();
    match execute(&action.to_string_lossy(), &rest) {
        Ok(code) => ExitCode::from(code),
        Err(err) => { eprintln!("EnvForge: {err}"); ExitCode::FAILURE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::atomic::{AtomicUsize, Ordering}};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = env::temp_dir().join(format!("envforge-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("fixture: {e}"),
                }
            }
        }
        fn write(&self, name: &str) { fs::write(self.0.join(name), "").unwrap(); }
        fn locked(&self) -> Workspace {
            self.write("pixi.toml");
            self.write("pixi.lock");
            Workspace::inspect(&self.0)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn detects_rust_workspace() {
        assert!(detect(Path::new(env!("CARGO_MANIFEST_DIR"))).contains(&"Rust"));
    }

    #[test]
    fn detects_multiple_manifests() {
        let fixture = Fixture::new();
        fixture.write("package.json");
        fixture.write("go.mod");
        assert_eq!(detect(&fixture.0), vec!["Node.js", "Go"]);
    }

    #[test]
    fn locked_install_pins_manifest() {
        let fixture = Fixture::new();
        let ws = fixture.locked();
        assert_eq!(pixi_args("install", &[], &ws).unwrap(), vec![
            OsString::from("install"), OsString::from("--locked"),
            OsString::from("--manifest-path"), fixture.0.join("pixi.toml").into_os_string()
        ]);
    }

    #[test]
    fn rejects_missing_manifest_and_lock() {
        let fixture = Fixture::new();
        assert!(pixi_args("install", &[], &Workspace::inspect(&fixture.0)).is_err());
        fixture.write("pixi.toml");
        assert!(pixi_args("run", &["test".into()], &Workspace::inspect(&fixture.0)).is_err());
    }

    #[test]
    fn does_not_select_parent_workspace() {
        let fixture = Fixture::new();
        fixture.locked();
        let child = fixture.0.join("child");
        fs::create_dir(&child).unwrap();
        assert!(Workspace::inspect(&child).require_locked().is_err());
    }

    #[test]
    fn rejects_invalid_arguments() {
        let fixture = Fixture::new();
        let ws = fixture.locked();
        assert!(pixi_args("run", &[], &ws).is_err());
        assert!(pixi_args("run", &["--help".into()], &ws).is_err());
        assert!(pixi_args("exec", &["".into()], &ws).is_err());
        assert!(pixi_args("install", &["--force".into()], &ws).is_err());
    }

    #[test]
    fn forwards_task_arguments() {
        let fixture = Fixture::new();
        let ws = fixture.locked();
        let args = vec![OsString::from("python"), OsString::from("hello world.py")];
        let result = pixi_args("run", &args, &ws).unwrap();
        assert_eq!(&result[5..], args.as_slice());
    }

    #[test]
    fn exec_bypasses_task_resolution() {
        let fixture = Fixture::new();
        let ws = fixture.locked();
        let result = pixi_args("exec", &["python".into(), "--version".into()], &ws).unwrap();
        assert_eq!(result[4], OsString::from("--executable"));
        assert_eq!(result[5], OsString::from("--"));
    }

    #[test]
    fn dependency_changes_are_explicit_and_pin_manifest() {
        let fixture = Fixture::new();
        assert!(pixi_args("add", &["python".into()], &Workspace::inspect(&fixture.0)).is_err());
        fixture.write("pixi.toml");
        let ws = Workspace::inspect(&fixture.0);
        let args = pixi_args("add", &["python=3.12".into()], &ws).unwrap();
        assert_eq!(args, vec![
            OsString::from("add"), OsString::from("--manifest-path"),
            fixture.0.join("pixi.toml").into_os_string(),
            OsString::from("--"), OsString::from("python=3.12")
        ]);
        assert!(pixi_args("remove", &["--all".into()], &ws).is_err());
        assert!(pixi_args("add", &[], &ws).is_err());
        assert!(pixi_args("lock", &["--help".into()], &ws).is_err());
        assert_eq!(pixi_args("lock", &[], &ws).unwrap().len(), 3);
    }

    #[test]
    fn init_refuses_existing_project_manifest() {
        let fixture = Fixture::new();
        let ws = Workspace::inspect(&fixture.0);
        assert_eq!(pixi_args("init", &[], &ws).unwrap(), vec![OsString::from("init"), OsString::from(".")]);
        fixture.write("pyproject.toml");
        assert!(pixi_args("init", &[], &Workspace::inspect(&fixture.0)).is_err());
    }
}
