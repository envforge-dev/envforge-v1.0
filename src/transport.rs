//! HTTPS transport for digest-pinned native bundles.
use crate::Result;
use reqwest::{blocking::Client, redirect::Policy, StatusCode, Url};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    sync::OnceLock,
    thread,
    time::Duration,
};

const ATTEMPTS: usize = 3;
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_CA: u64 = 1024 * 1024;

pub fn valid_url(value: &str) -> bool {
    value
        .strip_prefix("https://")
        .is_some_and(|authority| !authority.starts_with('/'))
        && value.len() <= 4096
        && !value
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace() || b"@#\\".contains(&b))
        && Url::parse(value).is_ok_and(|url| url.host().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ca_input_requires_bounded_regular_file() {
        let dir = env::temp_dir().join(format!("envforge-ca-{}", crate::nonce()));
        fs::create_dir(&dir).unwrap();
        let ca = dir.join("ca");
        fs::write(&ca, b"fixture").unwrap();
        assert_eq!(read_ca_bundle(&ca).unwrap(), b"fixture");
        #[cfg(unix)]
        {
            let link = dir.join("ca-link");
            std::os::unix::fs::symlink(&ca, &link).unwrap();
            assert_eq!(read_ca_bundle(&link).unwrap(), b"fixture");
        }
        File::options()
            .write(true)
            .open(&ca)
            .unwrap()
            .set_len(MAX_CA + 1)
            .unwrap();
        assert!(read_ca_bundle(&ca)
            .unwrap_err()
            .to_string()
            .contains("exceeds 1 MiB"));
        assert!(read_ca_bundle(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn ca_fifo_fails_without_waiting_for_a_writer() {
        let fifo = env::temp_dir().join(format!("envforge-ca-fifo-{}", crate::nonce()));
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        let (send, receive) = std::sync::mpsc::channel();
        let path = fifo.clone();
        thread::spawn(move || {
            let result = read_ca_bundle(&path).unwrap_err().to_string();
            let _ = send.send(result);
        });
        let result = receive.recv_timeout(Duration::from_secs(3));
        fs::remove_file(fifo).unwrap();
        assert!(result.unwrap().contains("regular certificate file"));
    }

    #[test]
    fn streaming_limit_applies_without_content_length() {
        let path = env::temp_dir().join(format!("envforge-stream-{}", crate::nonce()));
        let mut file = File::create_new(&path).unwrap();
        let failure = stream(&b"12345"[..], &mut file, 4).err().unwrap();
        assert!(failure.error.contains("download size limit"));
        assert!(!failure.retry);
        assert_eq!(file.metadata().unwrap().len(), 0);
        drop(file);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_ambiguous_and_credentialed_urls() {
        for url in [
            "http://localhost/pkg",
            "https:///localhost/pkg",
            "https://u:p@localhost/pkg",
            "https://localhost/pkg#fragment",
            "https://",
            "https://local host/pkg",
        ] {
            assert!(!valid_url(url), "{url}");
        }
        assert!(valid_url("https://localhost:443/pkg?token=example"));
    }
}

#[derive(Default)]
pub struct Transport(OnceLock<std::result::Result<Client, String>>);

fn client() -> Result<Client> {
    let mut builder = Client::builder()
        .use_rustls_tls()
        .https_only(true)
        .redirect(Policy::none())
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .connect_timeout(Duration::from_secs(10))
        .retry(reqwest::retry::never());
    if let Some(path) = env::var_os("ENVFORGE_CA_BUNDLE") {
        let pem = read_ca_bundle(std::path::Path::new(&path))
            .map_err(|e| format!("cannot read ENVFORGE_CA_BUNDLE: {e}"))?;
        let roots = reqwest::Certificate::from_pem_bundle(&pem)?;
        if roots.is_empty() {
            return Err("ENVFORGE_CA_BUNDLE contains no PEM certificates".into());
        }
        for root in roots {
            builder = builder.add_root_certificate(root);
        }
    }
    Ok(builder.build()?)
}

fn read_ca_bundle(path: &std::path::Path) -> Result<Vec<u8>> {
    fn validate(metadata: fs::Metadata) -> Result<()> {
        if !metadata.is_file() {
            return Err("expected a regular certificate file".into());
        }
        if metadata.len() > MAX_CA {
            return Err("certificate file exceeds 1 MiB".into());
        }
        Ok(())
    }

    validate(fs::metadata(path)?)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // A FIFO substituted after the path check must not block in open().
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    validate(file.metadata()?)?;
    let mut pem = Vec::new();
    file.take(MAX_CA + 1).read_to_end(&mut pem)?;
    if pem.len() as u64 > MAX_CA {
        return Err("certificate file exceeds 1 MiB".into());
    }
    Ok(pem)
}

struct Failure {
    error: String,
    retry: bool,
}

impl Failure {
    fn permanent(error: impl ToString) -> Self {
        Self {
            error: error.to_string(),
            retry: false,
        }
    }
    fn transient(error: impl ToString) -> Self {
        Self {
            error: error.to_string(),
            retry: true,
        }
    }
}

fn stream(
    mut body: impl Read,
    output: &mut File,
    max: usize,
) -> std::result::Result<String, Failure> {
    let mut sha = Sha256::new();
    let mut total = 0;
    let mut buffer = [0; 64 * 1024];
    loop {
        let n = match body.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result.map_err(|_| Failure::transient("interrupted HTTPS response body"))?,
        };
        if n == 0 {
            break;
        }
        total += n;
        if total > max {
            return Err(Failure::permanent(
                "HTTPS package exceeds download size limit",
            ));
        }
        sha.update(&buffer[..n]);
        output.write_all(&buffer[..n]).map_err(Failure::permanent)?;
    }
    Ok(format!("{:x}", sha.finalize()))
}

fn attempt(
    client: &Client,
    url: &str,
    expected: &str,
    max: usize,
    output: &mut File,
) -> std::result::Result<(), Failure> {
    let response = client
        .get(url)
        .timeout(ATTEMPT_TIMEOUT)
        .send()
        .map_err(|e| {
            if e.is_timeout() {
                Failure::transient("HTTPS package request timed out")
            } else {
                // TLS and certificate errors can also be classified as connect errors.
                Failure::permanent(format!("HTTPS package request failed: {}", e.without_url()))
            }
        })?;
    let status = response.status();
    if status.is_redirection() {
        return Err(Failure::permanent(
            "HTTPS package redirects are disabled; use the final HTTPS URL",
        ));
    }
    if matches!(
        status,
        StatusCode::REQUEST_TIMEOUT
            | StatusCode::TOO_MANY_REQUESTS
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
            | StatusCode::INTERNAL_SERVER_ERROR
    ) {
        return Err(Failure::transient(format!(
            "HTTPS package server returned {status}"
        )));
    }
    if status != StatusCode::OK {
        return Err(Failure::permanent(format!(
            "HTTPS package server returned {status}"
        )));
    }
    if response
        .content_length()
        .is_some_and(|size| size > max as u64)
    {
        return Err(Failure::permanent(
            "HTTPS package exceeds download size limit",
        ));
    }
    if stream(response, output, max)? != expected {
        return Err(Failure::permanent("downloaded package SHA-256 mismatch"));
    }
    output.sync_all().map_err(Failure::permanent)
}

impl Transport {
    pub fn download(&self, url: &str, expected: &str, max: usize, output: &mut File) -> Result<()> {
        use std::io::{Seek, SeekFrom};

        let client = self
            .0
            .get_or_init(|| client().map_err(|e| format!("HTTPS client setup failed: {e}")))
            .as_ref()
            .map_err(String::as_str)?;
        for index in 0..ATTEMPTS {
            match attempt(client, url, expected, max, output) {
                Ok(()) => return Ok(()),
                Err(failure) if failure.retry && index + 1 < ATTEMPTS => {
                    output.set_len(0)?;
                    output.seek(SeekFrom::Start(0))?;
                    thread::sleep(Duration::from_millis(100 << index));
                }
                Err(failure) => {
                    return Err(
                        format!("{} (attempt {} of {ATTEMPTS})", failure.error, index + 1).into(),
                    )
                }
            }
        }
        unreachable!("at least one download attempt is required")
    }
}
