"""Linux integration gate: real TLS, signed catalog, packaged Node.js, offline cache."""
import hashlib
import http.server
import os
from pathlib import Path
import platform
import shutil
import ssl
import subprocess
import sys
import tempfile
import threading

forge = Path(sys.argv[1]).resolve()

def command(cwd, *args, env=None, success=True):
    p = subprocess.run([str(a) for a in args], cwd=cwd, env=env, text=True,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
    if (p.returncode == 0) != success:
        raise AssertionError(f"{args}: {p.returncode}\n{p.stdout}\n{p.stderr}")
    return p.stdout.strip()

def run(cwd, *args, **kwargs):
    return command(cwd, forge, *args, **kwargs)

with tempfile.TemporaryDirectory(prefix="envforge-https-") as tmp:
    root = Path(tmp)
    producer = root / "producer"
    consumer = root / "consumer"
    mirror = root / "mirror"
    for p in (producer, consumer, mirror):
        p.mkdir()
    arch = {"x86_64": "x86_64", "aarch64": "aarch64"}[platform.machine()]
    target = f"linux-{arch}"
    node = Path(shutil.which("node")).resolve()
    version = command(producer, node, "--version").removeprefix("v")
    package = producer / "registry" / target / "node" / version
    (package / "bin").mkdir(parents=True)
    (package / "deps.txt").write_text("", encoding="utf-8")
    shutil.copyfile(node, package / "bin/node")
    archive = root / "node.efpkg"
    digest = run(producer, "pack", f"node={version}", archive)
    assert digest == hashlib.sha256(archive.read_bytes()).hexdigest()
    duplicate = root / "node-copy.efpkg"
    assert run(producer, "pack", f"node={version}", duplicate) == digest
    assert duplicate.read_bytes() == archive.read_bytes()

    key, public, signature = root / "sign.key", root / "sign.pub", root / "catalog.sig"
    cert, tlskey = root / "tls.crt", root / "tls.key"
    command(root, "openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", key)
    command(root, "openssl", "pkey", "-in", key, "-pubout", "-out", public)
    command(root, "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
            "-keyout", tlskey, "-out", cert)
    class Handler(http.server.BaseHTTPRequestHandler):
        hits = 0
        def do_GET(self):
            if self.path != "/node.efpkg":
                self.send_error(404)
                return
            type(self).hits += 1
            self.send_response(200)
            self.send_header("Content-Length", str(archive.stat().st_size))
            self.end_headers()
            with archive.open("rb") as src:
                shutil.copyfileobj(src, self.wfile)
        def log_message(self, *args):
            pass
    server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, tlskey)
    server.socket = ctx.wrap_socket(server.socket, server_side=True)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    url = f"https://localhost:{server.server_port}/node.efpkg"
    catalog = root / "catalog.txt"
    catalog.write_text(f"envforge-catalog-v1 {target}\nnode {version} {digest} {url}\n", encoding="utf-8")
    command(root, "openssl", "dgst", "-sha256", "-sign", key, "-out", signature, catalog)
    env = os.environ.copy()
    env["CURL_CA_BUNDLE"] = str(cert)
    env["NO_PROXY"] = "localhost,127.0.0.1"
    env["no_proxy"] = env["NO_PROXY"]
    spec = f"node={version}"
    try:
        run(consumer, "init")
        original = catalog.read_bytes()
        catalog.write_bytes(original + b"\n")
        run(consumer, "fetch-signed", catalog, signature, public, spec, env=env, success=False)
        assert Handler.hits == 0 and not (consumer / "registry").exists()
        catalog.write_bytes(original)
        run(consumer, "fetch-signed", catalog, signature, public, spec, env=env)
        assert Handler.hits == 1
    finally:
        server.shutdown()
        worker.join(timeout=5)
        server.server_close()

    # Re-fetch succeeds with the TLS server stopped and registry payload deleted.
    shutil.rmtree(consumer / "registry")
    run(consumer, "fetch-signed", catalog, signature, public, spec, env=env)
    assert Handler.hits == 1
    run(consumer, "add", spec)
    run(consumer, "lock")
    run(consumer, "install")
    run(consumer, "doctor")
    assert run(consumer, "exec", "node", "-e", "console.log(6*7)") == "42"
    lock = (consumer / "envforge.lock").read_bytes()
    run(mirror, "init")
    run(mirror, "import", spec, archive, digest)
    run(mirror, "add", spec)
    run(mirror, "lock")
    assert (mirror / "envforge.lock").read_bytes() == lock
    run(mirror, "install")
    assert run(mirror, "exec", "node", "--version") == "v" + version
    print("PASS: signed catalog, actual TLS, offline cache, real Node.js, reproducible lock")

    # Transfer the full locked runtime without contacting any registry.
    capsule = root / "node.efcap"
    capsule_hash = run(consumer, "capsule-export", capsule)
    assert capsule_hash == hashlib.sha256(capsule.read_bytes()).hexdigest()
    restored = root / "restored"
    run(root, "capsule-restore", capsule, capsule_hash, restored)
    assert (restored / "envforge.lock").read_bytes() == lock
    assert run(restored, "exec", "node", "-e", "console.log(7*6)") == "42"
    assert Handler.hits == 1
    print("PASS: verified offline full-environment capsule with real runtime")
