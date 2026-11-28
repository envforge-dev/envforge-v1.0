use std::{env, ffi::OsString, io, path::Path, process::{Command, ExitCode}};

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

fn help() {
    println!("EnvForge 0.1.0\nUsage: envforge <detect|doctor|init|install|run|help>\n  detect       Identify project manifests in current directory\n  doctor       Check tool availability\n  init         Initialize a Pixi workspace\n  install      Install using existing Pixi lock (no updates)\n  run <task> [args...]  Run a Pixi task or executable");
}

fn pixi_args(action: &str, args: &[OsString]) -> Result<Vec<OsString>, &'static str> {
    match action {
        "init" if args.is_empty() => Ok(vec!["init".into()]),
        "install" if args.is_empty() => Ok(vec!["install".into(), "--locked".into()]),
        "run" if !args.is_empty() && !args[0].to_string_lossy().starts_with('-') => {
            let mut result = vec!["run".into(), "--locked".into(), "--".into()];
            result.extend_from_slice(args);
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
        "doctor" if args.is_empty() => {
            let pixi = Command::new("pixi").arg("--version").output();
            match pixi {
                Ok(output) if output.status.success() => {
                    println!("Pixi: {}", String::from_utf8_lossy(&output.stdout).trim());
                    Ok(0)
                }
                _ => {
                    eprintln!("Pixi unavailable. Install from https://pixi.sh/ and check PATH.");
                    Ok(1)
                }
            }
        }
        "help" | "--help" | "-h" if args.is_empty() => { help(); Ok(0) }
        "--version" if args.is_empty() => { println!("envforge 0.1.0"); Ok(0) }
        "init" | "install" | "run" => {
            let command = match pixi_args(action, args) {
                Ok(command) => command,
                Err(message) => { eprintln!("{message}"); return Ok(2); }
            };
            let status = Command::new("pixi").args(command).status()?;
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
    #[test]
    fn detects_rust_workspace() {
        assert!(detect(Path::new(env!("CARGO_MANIFEST_DIR"))).contains(&"Rust"));
    }
    #[test]
    fn locked_install() {
        assert_eq!(pixi_args("install", &[]).unwrap(), vec![OsString::from("install"), OsString::from("--locked")]);
    }
    #[test]
    fn rejects_missing_task_and_extra_install_flags() {
        assert!(pixi_args("run", &[]).is_err());
        assert!(pixi_args("run", &["--help".into()]).is_err());
        assert!(pixi_args("install", &["--force".into()]).is_err());
    }
    #[test]
    fn forwards_task_arguments_without_shell() {
        let args = vec![OsString::from("python"), OsString::from("hello world.py")];
        let result = pixi_args("run", &args).unwrap();
        assert_eq!(&result[3..], args.as_slice());
    }
}
