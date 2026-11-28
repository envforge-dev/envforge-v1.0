"""Linux CPython runtime test: standard library, extension modules and offline capsule."""
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import sysconfig
import tempfile

forge = Path(sys.argv[1]).resolve()

def run(cwd, *args):
    p = subprocess.run([str(forge), *map(str, args)], cwd=cwd, text=True,
                       capture_output=True, timeout=180)
    if p.returncode:
        raise AssertionError(f"{args}: {p.returncode}\n{p.stdout}\n{p.stderr}")
    return p.stdout.strip()

def ignore(directory, names):
    return [n for n in names if n in {"__pycache__", "site-packages", "dist-packages", "test", "tests", "idlelib", "ensurepip", "tkinter", "turtledemo", "venv"}
            or n.startswith("config-") or n.startswith(".") or Path(directory, n).is_symlink()
            or n.endswith((".pyc", ".pyo"))]

with tempfile.TemporaryDirectory(prefix="envforge-python-") as temp:
    root = Path(temp)
    source = root / "source"
    source.mkdir()
    version = ".".join(map(str, sys.version_info[:3]))
    tag = f"linux-{platform.machine()}"
    package = source / "registry" / tag / "python" / version
    (package / "bin").mkdir(parents=True)
    (package / "deps.txt").write_text("", encoding="utf-8")
    shutil.copyfile(Path(sys.executable).resolve(), package / "bin" / "python")
    stdlib = Path(sysconfig.get_path("stdlib")).resolve()
    lib = package / "lib"
    lib.mkdir()
    shutil.copytree(stdlib, lib / f"python{sys.version_info.major}.{sys.version_info.minor}", ignore=ignore)
    libdir = Path(sysconfig.get_config_var("LIBDIR") or stdlib.parent)
    for name in {sysconfig.get_config_var("LDLIBRARY"), sysconfig.get_config_var("INSTSONAME")} - {None, ""}:
        candidate = libdir / name
        if candidate.is_file():
            shutil.copyfile(candidate, lib / name)
    run(source, "init")
    run(source, "add", f"python={version}")
    run(source, "lock")
    script = """import json, math, pathlib, sys, sqlite3
prefix = pathlib.Path(sys.prefix).resolve()
assert '.envforge' in prefix.parts, prefix
assert pathlib.Path(json.__file__).resolve().is_relative_to(prefix)
assert pathlib.Path(sqlite3.__file__).resolve().is_relative_to(prefix)
assert math.sqrt(1764) == 42
assert sqlite3.connect(':memory:').execute('select 42').fetchone() == (42,)
print('PYTHON_RUNTIME_OK')
"""
    (source / "app.py").write_text(script, encoding="utf-8")
    assert run(source, "start") == "PYTHON_RUNTIME_OK"
    run(source, "doctor")
    archive = root / "python.efcap"
    digest = run(source, "capsule-export", archive)
    dest = root / "restored"
    run(root, "capsule-restore", archive, digest, dest)
    assert not (dest / "app.py").exists()
    (dest / "app.py").write_text(script, encoding="utf-8")
    assert run(dest, "start") == "PYTHON_RUNTIME_OK"
    assert (dest / "envforge.lock").read_bytes() == (source / "envforge.lock").read_bytes()
    print("PASS: real packaged CPython, standard library, sqlite extension, offline restore and start")
