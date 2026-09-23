use doza_core::download::{download_all, no_progress, Task, Verified};
use sha1::{Digest, Sha1};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Tiny HTTP server: `/n` returns `n` repeated n*100 times.
async fn serve(hits: Arc<AtomicUsize>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let hits = hits.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/0")
                    .trim_start_matches('/')
                    .to_string();
                hits.fetch_add(1, Ordering::SeqCst);
                let body = body_for(&path);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
            });
        }
    });
    format!("http://{addr}")
}

fn body_for(path: &str) -> Vec<u8> {
    let n: usize = path.parse().unwrap_or(1);
    path.repeat(n * 100).into_bytes()
}

fn sha1(b: &[u8]) -> String {
    hex::encode(Sha1::digest(b))
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_verifies_and_skips() {
    let hits = Arc::new(AtomicUsize::new(0));
    let base = serve(hits.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let verified = Arc::new(Verified::load(dir.path().join("verified.json")));

    let tasks: Vec<Task> = (1..=40)
        .map(|i| {
            let body = body_for(&i.to_string());
            Task::new(format!("{base}/{i}"), dir.path().join(format!("f/{i}.bin")))
                .sha1(Some(sha1(&body)))
                .size(Some(body.len() as u64))
        })
        .collect();

    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let s2 = seen.clone();
    let progress: doza_core::download::ProgressFn = Arc::new(move |p| s2.lock().unwrap().push(p));
    download_all(&client, tasks.clone(), 8, &verified, "libraries", &progress)
        .await
        .unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 40);
    let last = seen.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.done_files, 40);
    assert_eq!(last.done_bytes, last.total_bytes);
    assert_eq!(
        std::fs::read(dir.path().join("f/7.bin")).unwrap(),
        body_for("7")
    );

    // Second run: nothing to fetch.
    download_all(
        &client,
        tasks.clone(),
        8,
        &verified,
        "libraries",
        &no_progress(),
    )
    .await
    .unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 40);

    // A corrupted file is detected and fetched again.
    std::fs::write(dir.path().join("f/3.bin"), vec![b'x'; 300]).unwrap();
    let fresh = Arc::new(Verified::load(dir.path().join("none.json")));
    download_all(&client, tasks, 8, &fresh, "libraries", &no_progress())
        .await
        .unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 41);
    assert_eq!(
        std::fs::read(dir.path().join("f/3.bin")).unwrap(),
        body_for("3")
    );

    // Wrong checksum fails and leaves no file behind.
    let bad =
        Task::new(format!("{base}/5"), dir.path().join("bad.bin")).sha1(Some("00".repeat(20)));
    let err = download_all(&client, vec![bad], 1, &verified, "x", &no_progress()).await;
    assert!(err.is_err());
    assert!(!dir.path().join("bad.bin").exists());
}
