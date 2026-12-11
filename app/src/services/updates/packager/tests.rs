use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use tokio::sync::mpsc::unbounded_channel;

use super::*;

const INSTALLER: &[u8] = b"not a real installer";

/// Uma "release" num servidor local: `latest.json` anunciando `version` e o
/// instalador com assinatura que não confere. Vive enquanto o teste.
fn release(version: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let platform = format!(r#"{{"url":"{base}/setup.exe","signature":"AAAA","format":"nsis"}}"#);
    let manifest = format!(
        r#"{{"version":"{version}","platforms":{{"windows-x86_64":{platform},"linux-x86_64":{platform}}}}}"#
    );
    thread::spawn(move || serve(&listener, &manifest));
    format!("{base}/latest.json")
}

fn serve(listener: &TcpListener, manifest: &str) {
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request = String::new();
        reader.read_line(&mut request).unwrap();
        let mut header = String::new();
        while reader.read_line(&mut header).unwrap() > 2 {
            header.clear();
        }
        let (status, body) = match request.split(' ').nth(1) {
            Some("/latest.json") => ("200 OK", manifest.as_bytes()),
            Some("/setup.exe") => ("200 OK", INSTALLER),
            _ => ("404 Not Found", &b""[..]),
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
    }
}

fn source(endpoint: &str) -> PackagerUpdateSource {
    PackagerUpdateSource::new("0.1.0", endpoint, "key").unwrap()
}

#[tokio::test]
async fn newer_release_in_the_manifest_is_found() {
    let found = source(&release("0.2.0")).check().await;
    assert_eq!(found, Ok(Some(UpdateVersion::new("0.2.0"))));
}

#[tokio::test]
async fn release_of_the_installed_version_finds_nothing() {
    let found = source(&release("0.1.0")).check().await;
    assert_eq!(found, Ok(None));
}

#[tokio::test]
async fn missing_manifest_is_a_check_failure() {
    let endpoint = release("0.2.0").replace("latest.json", "gone.json");
    let found = source(&endpoint).check().await;
    assert!(matches!(found, Err(UpdateFailure::Check(_))), "{found:?}");
}

#[tokio::test]
async fn refused_signature_fails_the_download_after_the_chunks() {
    let source = source(&release("0.2.0"));
    source.check().await.unwrap();
    let (sender, mut chunks) = unbounded_channel();
    let downloaded = source.download(sender).await;
    assert!(
        matches!(downloaded, Err(UpdateFailure::Download(_))),
        "{downloaded:?}"
    );
    let mut received = 0;
    while let Some(chunk) = chunks.recv().await {
        assert!(chunk.bytes > 0);
        assert_eq!(chunk.total, Some(20));
        received += chunk.bytes;
    }
    assert_eq!(received, 20);
}

#[tokio::test]
async fn download_and_install_without_a_check_find_nothing() {
    let source = source("http://127.0.0.1:9/latest.json");
    let (sender, _receiver) = unbounded_channel();
    assert_eq!(
        source.download(sender).await,
        Err(UpdateFailure::NothingFound)
    );
    assert_eq!(
        source.install(Vec::new()).await,
        Err(UpdateFailure::NothingFound)
    );
}

#[test]
fn current_version_that_is_not_semver_is_refused_citing_it() {
    let refused = PackagerUpdateSource::new("um", UPDATE_ENDPOINT, "key");
    let message = refused.err().map(|failure| failure.to_string());
    assert!(message.is_some_and(|message| message.contains("\"um\"")));
}

#[tokio::test]
async fn placeholder_key_never_checks() {
    let source = source_for("SUBSTITUA_X", false);
    assert_eq!(source.check().await, Ok(None));
}

#[tokio::test]
async fn debug_build_never_checks() {
    let source = source_for("a-real-key", true);
    assert_eq!(source.check().await, Ok(None));
}
