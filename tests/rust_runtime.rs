//! Rust-only integration orchestration. The packaged fixture is also compiled Rust.
//! Linux TLS uses OpenSSL to generate fixtures and serve test responses.
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let p = env::temp_dir().join(format!(
                "envforge-rust-runtime-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("temp directory: {e}"),
            }
        }
    }
    fn dir(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::create_dir(&p).unwrap();
        p
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn checked(cmd: &mut Command) -> Output {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(
        out.status.success(),
        "{cmd:?}: {:?}\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}
fn forge(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_envforge"));
    cmd.current_dir(root);
    cmd
}
fn run(root: &Path, args: &[&str]) -> String {
    String::from_utf8(checked(forge(root).args(args)).stdout)
        .unwrap()
        .trim()
        .to_owned()
}
fn platform() -> String {
    format!("{}-{}", env::consts::OS, env::consts::ARCH)
}
fn digest(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}
fn make_package(root: &Path, name: &str, version: &str) -> PathBuf {
    let p = root
        .join("registry")
        .join(platform())
        .join(name)
        .join(version);
    fs::create_dir_all(p.join("bin")).unwrap();
    fs::write(p.join("deps.txt"), "").unwrap();
    p
}

fn compile_rust_app(root: &Path) {
    let package = make_package(root, "rust-demo", "1.0.0");
    let code = root.join("fixture.rs");
    fs::write(
        &code,
        r#"
fn main() {
    let program = std::env::current_exe().unwrap();
    let prefix = program.parent().unwrap().parent().unwrap();
    let payload = std::fs::read_to_string(prefix.join("share/demo/message.txt")).unwrap();
    assert_eq!(payload, "verified runtime");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("fail") { std::process::exit(23); }
    println!("RUST_RUNTIME_OK: {}", args.join("|"));
}
"#,
    )
    .unwrap();
    let executable = package
        .join("bin")
        .join(if cfg!(windows) { "demo.exe" } else { "demo" });
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    checked(
        Command::new(rustc)
            .arg("--edition=2021")
            .arg(&code)
            .arg("-o")
            .arg(&executable),
    );
    fs::create_dir_all(package.join("share/demo")).unwrap();
    fs::write(package.join("share/demo/message.txt"), "verified runtime").unwrap();
}

#[test]
fn compiled_rust_runtime_and_capsule_roundtrip() {
    let temp = Temp::new();
    let root = temp.dir("producer");
    compile_rust_app(&root);
    run(&root, &["init"]);
    run(&root, &["add", "rust-demo=1.0.0"]);
    run(&root, &["lock"]);
    let lock = fs::read(root.join("envforge.lock")).unwrap();
    assert_eq!(
        run(&root, &["start", "demo", "hello world", "42"]),
        "RUST_RUNTIME_OK: hello world|42"
    );
    let fail = forge(&root)
        .args(["exec", "demo", "fail"])
        .output()
        .unwrap();
    assert_eq!(fail.status.code(), Some(23));
    run(&root, &["doctor"]);

    let cap = temp.0.join("rust.efcap");
    let cap2 = temp.0.join("second.efcap");
    let sha = run(&root, &["capsule-export", cap.to_str().unwrap()]);
    assert_eq!(sha, digest(&cap));
    assert_eq!(run(&root, &["capsule-export", cap2.to_str().unwrap()]), sha);
    assert_eq!(fs::read(&cap).unwrap(), fs::read(cap2).unwrap());
    let restored = temp.0.join("restored");
    run(
        &temp.0,
        &[
            "capsule-restore",
            cap.to_str().unwrap(),
            &sha,
            restored.to_str().unwrap(),
        ],
    );
    assert!(!restored.join("fixture.rs").exists());
    assert_eq!(fs::read(restored.join("envforge.lock")).unwrap(), lock);
    assert_eq!(
        run(&restored, &["start", "demo", "offline"]),
        "RUST_RUNTIME_OK: offline"
    );
    run(&restored, &["doctor"]);
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::{
        net::{TcpListener, TcpStream},
        process::{Child, Stdio},
        thread,
        time::{Duration, Instant},
    };

    struct Server(Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn openssl(root: &Path, args: &[&str]) {
        checked(Command::new("openssl").current_dir(root).args(args));
    }
    fn start_tls(root: &Path) -> (Server, u16) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let address = format!("127.0.0.1:{port}");
        let mut server = Server(
            Command::new("openssl")
                .current_dir(root)
                .args([
                    "s_server",
                    "-accept",
                    &address,
                    "-cert",
                    "tls.crt",
                    "-key",
                    "tls.key",
                    "-WWW",
                    "-http_server_binmode",
                    "-quiet",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(
                server.0.try_wait().unwrap().is_none(),
                "TLS test server exited early"
            );
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                break;
            }
            assert!(Instant::now() < deadline, "TLS test server not ready");
            thread::sleep(Duration::from_millis(40));
        }
        (server, port)
    }

    // Serve precise HTTP framing over real TLS, including broken responses that
    // the OpenSSL file server cannot produce.
    fn scripted_tls(root: &Path, responses: Vec<Vec<u8>>) -> (u16, thread::JoinHandle<()>) {
        use rustls::{
            pki_types::{CertificateDer, PrivateKeyDer},
            ServerConfig, ServerConnection, StreamOwned,
        };
        use std::io::{Read, Write};

        openssl(
            root,
            &[
                "x509", "-in", "tls.crt", "-outform", "DER", "-out", "tls.der",
            ],
        );
        openssl(
            root,
            &[
                "pkcs8", "-topk8", "-nocrypt", "-in", "tls.key", "-outform", "DER", "-out",
                "key.der",
            ],
        );
        let cert = CertificateDer::from(fs::read(root.join("tls.der")).unwrap());
        let key = PrivateKeyDer::try_from(fs::read(root.join("key.der")).unwrap()).unwrap();
        let config = std::sync::Arc::new(
            ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(vec![cert], key)
                .unwrap(),
        );
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            for response in responses {
                let deadline = Instant::now() + Duration::from_secs(10);
                let socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(Instant::now() < deadline, "expected another HTTPS attempt");
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(e) => panic!("{e}"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let conn = ServerConnection::new(config.clone()).unwrap();
                let mut tls = StreamOwned::new(conn, socket);
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    assert!(request.len() < 8192, "request headers too large");
                    let mut byte = [0];
                    tls.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                }
                tls.write_all(&response).unwrap();
                tls.conn.send_close_notify();
                tls.flush().unwrap();
            }
        });
        (port, server)
    }

    fn tls_certificate(root: &Path) {
        openssl(
            root,
            &[
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=EnvForge Test Root",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign",
                "-keyout",
                "ca.key",
                "-out",
                "ca.crt",
            ],
        );
        openssl(
            root,
            &[
                "req",
                "-new",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-subj",
                "/CN=localhost",
                "-keyout",
                "tls.key",
                "-out",
                "tls.csr",
            ],
        );
        fs::write(root.join("tls.ext"),
            "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n").unwrap();
        openssl(
            root,
            &[
                "x509",
                "-req",
                "-in",
                "tls.csr",
                "-CA",
                "ca.crt",
                "-CAkey",
                "ca.key",
                "-set_serial",
                "1",
                "-days",
                "1",
                "-extfile",
                "tls.ext",
                "-out",
                "tls.crt",
            ],
        );
    }

    #[test]
    fn signed_expiry_and_rollback_are_enforced_before_cache_access() {
        if env::var_os("ENVFORGE_TEST_TLS").is_none() {
            return;
        }
        let temp = Temp::new();
        let producer = temp.dir("producer");
        let consumer = temp.dir("consumer");
        let trust = temp.0.join("trust");
        make_package(&producer, "demo", "1.0.0");
        let bundle = consumer.join("demo.efpkg");
        let sha = run(&producer, &["pack", "demo=1.0.0", bundle.to_str().unwrap()]);
        let cache = consumer.join(".envforge/cache");
        fs::create_dir_all(&cache).unwrap();
        fs::copy(&bundle, cache.join(format!("{sha}.efpkg"))).unwrap();
        openssl(
            &consumer,
            &[
                "genpkey",
                "-quiet",
                "-algorithm",
                "RSA",
                "-pkeyopt",
                "rsa_keygen_bits:2048",
                "-out",
                "private",
            ],
        );
        openssl(
            &consumer,
            &["pkey", "-in", "private", "-pubout", "-out", "public"],
        );
        let command = || {
            let mut command = forge(&consumer);
            command.env("ENVFORGE_TRUST_DIR", &trust);
            command
        };
        let row = format!("demo 1.0.0 {sha} https://example.invalid/demo.efpkg\n");
        let catalog = |sequence, expires| {
            format!(
            "envforge-catalog-v2 {}\nrepository example.tools\nsequence {sequence}\nexpires {expires}\n\n{row}", platform()
        )
        };
        let sign = |contents: &str| {
            fs::write(consumer.join("catalog"), contents).unwrap();
            openssl(
                &consumer,
                &[
                    "dgst",
                    "-sha256",
                    "-sign",
                    "private",
                    "-out",
                    "signature",
                    "catalog",
                ],
            );
        };
        let protected = || {
            let mut cmd = command();
            cmd.args([
                "fetch-signed-protected",
                "example.tools",
                "catalog",
                "signature",
                "public",
                "demo=1.0.0",
            ]);
            cmd
        };
        let rejected = |cmd: &mut Command, error| {
            let out = cmd.output().unwrap();
            assert!(!out.status.success());
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(error),
                "{out:?}"
            );
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let future = now + 600;
        sign(&catalog(2, future));
        rejected(&mut protected(), "trust policy is missing");
        checked(command().args(["catalog-enroll", "example.tools", "public", "2"]));
        rejected(
            command().args(["catalog-enroll", "example.tools", "public", "1"]),
            "already enrolled",
        );
        sign(&catalog(1, future));
        rejected(&mut protected(), "rollback");
        sign(&catalog(50, now));
        rejected(&mut protected(), "has expired");
        assert!(!consumer.join("registry").exists());
        sign(&catalog(2, future));
        checked(&mut protected());
        checked(&mut protected());
        let busy = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(trust.join("policy.lock"))
            .unwrap();
        busy.lock().unwrap();
        rejected(&mut protected(), "another EnvForge operation");
        drop(busy);
        sign(&catalog(2, future + 1));
        rejected(&mut protected(), "changed at the trusted sequence");
        sign(&catalog(3, future));
        fs::write(consumer.join("catalog"), catalog(3, future + 1)).unwrap();
        rejected(&mut protected(), "signature verification failed");
        sign(&catalog(3, future));
        // Advancing authorization is durable even if the subsequent import fails.
        fs::write(cache.join(format!("{sha}.efpkg")), b"bad").unwrap();
        rejected(&mut protected(), "SHA-256 mismatch");
        sign(&catalog(2, future));
        rejected(&mut protected(), "rollback");
        sign(&format!("envforge-catalog-v1 {}\n{row}", platform()));
        rejected(
            command().args([
                "fetch-signed",
                "catalog",
                "signature",
                "public",
                "demo=1.0.0",
            ]),
            "legacy catalog refused",
        );
        openssl(
            &consumer,
            &[
                "genpkey",
                "-quiet",
                "-algorithm",
                "RSA",
                "-pkeyopt",
                "rsa_keygen_bits:2048",
                "-out",
                "new-private",
            ],
        );
        openssl(
            &consumer,
            &[
                "pkey",
                "-in",
                "new-private",
                "-pubout",
                "-out",
                "new-public",
            ],
        );
        rejected(
            command().args([
                "catalog-rotate",
                "example.tools",
                "public",
                "new-public",
                "3",
            ]),
            "above the recorded sequence",
        );
        checked(command().args([
            "catalog-rotate",
            "example.tools",
            "public",
            "new-public",
            "4",
        ]));
        sign(&catalog(4, future));
        rejected(&mut protected(), "does not match enrolled publisher");
        sign(&format!("envforge-catalog-v1 {}\n{row}", platform()));
        rejected(
            command().args([
                "fetch-signed",
                "catalog",
                "signature",
                "public",
                "demo=1.0.0",
            ]),
            "legacy catalog refused",
        );
        fs::write(consumer.join("catalog"), catalog(4, future)).unwrap();
        openssl(
            &consumer,
            &[
                "dgst",
                "-sha256",
                "-sign",
                "new-private",
                "-out",
                "signature",
                "catalog",
            ],
        );
        fs::copy(&bundle, cache.join(format!("{sha}.efpkg"))).unwrap();
        checked(command().args([
            "fetch-signed-protected",
            "example.tools",
            "catalog",
            "signature",
            "new-public",
            "demo=1.0.0",
        ]));
        fs::remove_file(trust.join("catalog-policy")).unwrap();
        sign(&catalog(4, future));
        rejected(&mut protected(), "cannot read publisher trust policy");
    }

    #[test]
    fn rejects_valid_signatures_from_weak_publisher_keys() {
        if env::var_os("ENVFORGE_TEST_TLS").is_none() {
            return;
        }
        let temp = Temp::new();
        let root = &temp.0;
        fs::write(
            root.join("catalog"),
            format!("envforge-catalog-v1 {}\n", platform()),
        )
        .unwrap();
        for (bits, expected) in [
            (1024, "RSA publisher key must be at least 2048 bits"),
            (2048, "package absent from signed catalog"),
        ] {
            let parameter = format!("rsa_keygen_bits:{bits}");
            openssl(
                root,
                &[
                    "genpkey",
                    "-quiet",
                    "-algorithm",
                    "RSA",
                    "-pkeyopt",
                    &parameter,
                    "-out",
                    "publisher",
                ],
            );
            openssl(
                root,
                &[
                    "dgst",
                    "-sha256",
                    "-sign",
                    "publisher",
                    "-out",
                    "signature",
                    "catalog",
                ],
            );
            for key_format in ["-pubout", "-RSAPublicKey_out"] {
                openssl(
                    root,
                    &["rsa", "-in", "publisher", key_format, "-out", "public"],
                );
                let result = forge(root)
                    .args([
                        "fetch-signed",
                        "catalog",
                        "signature",
                        "public",
                        "absent=1.0.0",
                    ])
                    .output()
                    .unwrap();
                assert!(!result.status.success());
                assert!(
                    String::from_utf8_lossy(&result.stderr).contains(expected),
                    "{result:?}"
                );
                assert!(!root.join(".envforge").exists());
            }
        }
    }

    #[test]
    fn https_retries_and_rejects_unsafe_responses() {
        if env::var_os("ENVFORGE_TEST_TLS").is_none() {
            return;
        }
        let temp = Temp::new();
        let producer = temp.dir("producer");
        make_package(&producer, "demo", "1.0.0");
        let archive = temp.0.join("demo.efpkg");
        let sha = run(
            &producer,
            &["pack", "demo=1.0.0", archive.to_str().unwrap()],
        );
        let data = fs::read(archive).unwrap();
        let mut valid = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            data.len()
        )
        .into_bytes();
        valid.extend_from_slice(&data);
        let truncated = valid[..valid.len() - 1].to_vec();
        let cases = [
            ("redirect", vec![b"HTTP/1.1 302 Found\r\nLocation: http://localhost/unsafe\r\nContent-Length: 0\r\n\r\n".to_vec()], Some("redirects are disabled")),
            ("oversized", vec![b"HTTP/1.1 200 OK\r\nContent-Length: 134217729\r\n\r\n".to_vec()], Some("download size limit")),
            ("corrupt", vec![b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nbad".to_vec()], Some("SHA-256 mismatch")),
            ("interrupted", vec![truncated.clone(); 3], Some("attempt 3 of 3")),
            ("retry", vec![b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\nContent-Length: 0\r\n\r\n".to_vec(), truncated, valid], None),
        ];
        tls_certificate(&temp.0);
        for (name, responses, expected_error) in cases {
            let root = temp.dir(name);
            let (port, server) = scripted_tls(&temp.0, responses);
            let url = format!("https://localhost:{port}/demo.efpkg");
            let output = forge(&root)
                .args(["fetch", "demo=1.0.0", &url, &sha])
                .env("ENVFORGE_CA_BUNDLE", temp.0.join("ca.crt"))
                .env("NO_PROXY", "localhost")
                .env("no_proxy", "localhost")
                .output()
                .unwrap();
            server.join().unwrap();
            let cache = root.join(".envforge/cache");
            if let Some(error) = expected_error {
                assert!(!output.status.success());
                assert!(
                    String::from_utf8_lossy(&output.stderr).contains(error),
                    "{output:?}"
                );
                assert_eq!(fs::read_dir(cache).unwrap().count(), 0);
                assert!(!root.join("registry").exists());
            } else {
                assert!(output.status.success(), "{output:?}");
                assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
                assert_eq!(digest(&cache.join(format!("{sha}.efpkg"))), sha);
            }
        }
    }

    #[test]
    fn signed_https_node_runtime_and_offline_cache() {
        // Explicit opt-in for local runs. CI executes this test with the variable set.
        if env::var_os("ENVFORGE_TEST_TLS").is_none() {
            return;
        }
        let temp = Temp::new();
        let producer = temp.dir("producer");
        let consumer = temp.dir("consumer");
        let mirror = temp.dir("mirror");
        let node = String::from_utf8(
            checked(Command::new("node").args(["-p", "process.execPath"])).stdout,
        )
        .unwrap();
        let node = PathBuf::from(node.trim());
        let v = String::from_utf8(checked(Command::new(&node).arg("--version")).stdout).unwrap();
        let version = v.trim().strip_prefix('v').unwrap();
        let spec = format!("node={version}");
        let package = make_package(&producer, "node", version);
        fs::copy(node, package.join("bin/node")).unwrap();
        let archive = temp.0.join("node.efpkg");
        let sha = run(&producer, &["pack", &spec, archive.to_str().unwrap()]);
        assert_eq!(sha, digest(&archive));
        make_package(&producer, "helper", "1.0.0");
        let helper_archive = temp.0.join("helper.efpkg");
        let helper_sha = run(
            &producer,
            &["pack", "helper=1.0.0", helper_archive.to_str().unwrap()],
        );
        assert_eq!(helper_sha, digest(&helper_archive));

        openssl(
            &temp.0,
            &[
                "genpkey",
                "-algorithm",
                "RSA",
                "-pkeyopt",
                "rsa_keygen_bits:2048",
                "-out",
                "publisher.key",
            ],
        );
        openssl(
            &temp.0,
            &[
                "pkey",
                "-in",
                "publisher.key",
                "-pubout",
                "-out",
                "publisher.pub",
            ],
        );
        tls_certificate(&temp.0);
        let (server, port) = start_tls(&temp.0);
        let cat = temp.0.join("catalog.txt");
        let sig = temp.0.join("catalog.sig");
        let key = temp.0.join("publisher.pub");
        let data = format!("envforge-catalog-v1 {}\nnode {version} {sha} https://localhost:{port}/node.efpkg\nhelper 1.0.0 {helper_sha} https://localhost:{port}/helper.efpkg\n", platform());
        fs::write(&cat, &data).unwrap();
        openssl(
            &temp.0,
            &[
                "dgst",
                "-sha256",
                "-sign",
                "publisher.key",
                "-out",
                "catalog.sig",
                "catalog.txt",
            ],
        );
        let fetch = || {
            let mut cmd = forge(&consumer);
            cmd.arg("fetch-signed-many")
                .arg(&cat)
                .arg(&sig)
                .arg(&key)
                .arg(&spec)
                .arg("helper=1.0.0")
                .env("ENVFORGE_CA_BUNDLE", temp.0.join("ca.crt"))
                .env("NO_PROXY", "localhost,127.0.0.1")
                .env("no_proxy", "localhost,127.0.0.1");
            cmd
        };
        run(&consumer, &["init"]);
        fs::write(&cat, format!("{data}\n")).unwrap();
        assert!(!fetch().output().unwrap().status.success());
        assert!(!consumer.join("registry").exists());
        fs::write(&cat, &data).unwrap();
        assert!(
            !fetch().arg(&spec).output().unwrap().status.success(),
            "duplicate request must fail"
        );
        assert!(
            !fetch()
                .arg("absent=1.0.0")
                .output()
                .unwrap()
                .status
                .success(),
            "absent request must fail"
        );
        assert!(!consumer.join("registry").exists());
        let untrusted = fetch().env_remove("ENVFORGE_CA_BUNDLE").output().unwrap();
        assert!(!untrusted.status.success());
        assert!(String::from_utf8_lossy(&untrusted.stderr).contains("HTTPS package request failed"));
        let wrong_host = forge(&consumer)
            .args([
                "fetch",
                "helper=1.0.0",
                &format!("https://127.0.0.1:{port}/helper.efpkg"),
                &helper_sha,
            ])
            .env("ENVFORGE_CA_BUNDLE", temp.0.join("ca.crt"))
            .env("NO_PROXY", "127.0.0.1")
            .env("no_proxy", "127.0.0.1")
            .output()
            .unwrap();
        assert!(!wrong_host.status.success());
        assert!(
            String::from_utf8_lossy(&wrong_host.stderr).contains("HTTPS package request failed")
        );
        let malformed = temp.0.join("malformed.pub");
        fs::write(&malformed, b"not a public key").unwrap();
        let bad_key = forge(&consumer)
            .arg("fetch-signed")
            .arg(&cat)
            .arg(&sig)
            .arg(malformed)
            .arg(&spec)
            .output()
            .unwrap();
        assert!(!bad_key.status.success());
        assert!(String::from_utf8_lossy(&bad_key.stderr).contains("invalid RSA public key"));

        // One worker succeeds while the other receives bytes with the wrong digest.
        fs::write(&cat, data.replace(&helper_sha, &"0".repeat(64))).unwrap();
        openssl(
            &temp.0,
            &[
                "dgst",
                "-sha256",
                "-sign",
                "publisher.key",
                "-out",
                "catalog.sig",
                "catalog.txt",
            ],
        );
        let failure = fetch().output().unwrap();
        assert!(!failure.status.success());
        assert!(
            String::from_utf8_lossy(&failure.stderr)
                .contains("helper=1.0.0: downloaded package SHA-256 mismatch"),
            "{failure:?}"
        );
        assert!(!consumer.join("registry").exists());
        let cache = consumer.join(".envforge/cache");
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
        assert_eq!(digest(&cache.join(format!("{sha}.efpkg"))), sha);
        fs::write(&cat, &data).unwrap();
        openssl(
            &temp.0,
            &[
                "dgst",
                "-sha256",
                "-sign",
                "publisher.key",
                "-out",
                "catalog.sig",
                "catalog.txt",
            ],
        );
        checked(&mut fetch());
        let helper_cached = consumer
            .join(".envforge/cache")
            .join(format!("{helper_sha}.efpkg"));
        assert_eq!(digest(&helper_cached), helper_sha);
        assert!(consumer
            .join("registry")
            .join(platform())
            .join("helper/1.0.0/deps.txt")
            .is_file());
        let cached = consumer
            .join(".envforge/cache")
            .join(format!("{sha}.efpkg"));
        assert_eq!(digest(&cached), sha);
        drop(server);
        fs::remove_dir_all(consumer.join("registry")).unwrap();
        checked(&mut fetch());
        assert!(consumer
            .join("registry")
            .join(platform())
            .join("helper/1.0.0/deps.txt")
            .is_file());
        // Preserve explicit single-package signed fetch coverage on an offline cache hit.
        checked(
            forge(&consumer)
                .arg("fetch-signed")
                .arg(&cat)
                .arg(&sig)
                .arg(&key)
                .arg(&spec),
        );
        openssl(
            &temp.0,
            &[
                "rsa",
                "-in",
                "publisher.key",
                "-RSAPublicKey_out",
                "-out",
                "publisher-pkcs1.pub",
            ],
        );
        checked(
            forge(&consumer)
                .arg("fetch-signed")
                .arg(&cat)
                .arg(&sig)
                .arg(temp.0.join("publisher-pkcs1.pub"))
                .arg(&spec),
        );

        run(&consumer, &["add", &spec]);
        run(&consumer, &["lock"]);
        run(&consumer, &["install"]);
        run(&consumer, &["doctor"]);
        assert_eq!(
            run(&consumer, &["exec", "node", "-e", "console.log(6*7)"]),
            "42"
        );
        let lock = fs::read(consumer.join("envforge.lock")).unwrap();
        run(&mirror, &["init"]);
        run(&mirror, &["import", &spec, archive.to_str().unwrap(), &sha]);
        run(&mirror, &["add", &spec]);
        run(&mirror, &["lock"]);
        assert_eq!(fs::read(mirror.join("envforge.lock")).unwrap(), lock);
        let capsule = temp.0.join("node.efcap");
        let capsule_sha = run(&consumer, &["capsule-export", capsule.to_str().unwrap()]);
        let restored = temp.0.join("restored");
        run(
            &temp.0,
            &[
                "capsule-restore",
                capsule.to_str().unwrap(),
                &capsule_sha,
                restored.to_str().unwrap(),
            ],
        );
        assert_eq!(fs::read(restored.join("envforge.lock")).unwrap(), lock);
        assert_eq!(
            run(&restored, &["start", "node", "-e", "console.log(7*6)"]),
            "42"
        );
    }
}

#[test]
fn shared_cache_reuses_verified_bundle_across_workspaces() {
    let temp = Temp::new();
    let producer = temp.dir("producer");
    let one = temp.dir("one");
    let two = temp.dir("two");
    let cache = temp.dir("shared");
    compile_rust_app(&producer);
    let archive = temp.0.join("demo.efpkg");
    let sha = run(
        &producer,
        &["pack", "rust-demo=1.0.0", archive.to_str().unwrap()],
    );
    let cached = cache.join(format!("{sha}.efpkg"));
    fs::copy(&archive, &cached).unwrap();
    for project in [&one, &two] {
        checked(
            forge(project)
                .args([
                    "fetch",
                    "rust-demo=1.0.0",
                    "https://example.invalid/demo.efpkg",
                    &sha,
                ])
                .env("ENVFORGE_CACHE_DIR", &cache),
        );
        assert!(!project.join(".envforge/cache").exists());
        run(project, &["init"]);
        run(project, &["add", "rust-demo=1.0.0"]);
        run(project, &["lock"]);
        assert_eq!(
            run(project, &["start", "demo", "shared"]),
            "RUST_RUNTIME_OK: shared"
        );
    }
    assert_eq!(
        fs::read(one.join("envforge.lock")).unwrap(),
        fs::read(two.join("envforge.lock")).unwrap()
    );
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
    fs::write(&cached, b"corrupt").unwrap();
    let three = temp.dir("three");
    assert!(!forge(&three)
        .args([
            "fetch",
            "rust-demo=1.0.0",
            "https://example.invalid/demo.efpkg",
            &sha
        ])
        .env("ENVFORGE_CACHE_DIR", &cache)
        .output()
        .unwrap()
        .status
        .success());
    assert!(!three.join("registry").exists());
    assert!(!forge(&three)
        .args([
            "fetch",
            "rust-demo=1.0.0",
            "https://example.invalid/demo.efpkg",
            &sha
        ])
        .env("ENVFORGE_CACHE_DIR", "relative-cache")
        .output()
        .unwrap()
        .status
        .success());
    assert!(!three.join("relative-cache").exists());
}
