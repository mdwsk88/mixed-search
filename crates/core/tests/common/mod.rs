//! Stand-ins for search engines on this computer.

use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Seen {
    pub line: String,
    pub head: String,
    pub body: String,
}

pub struct Stub {
    pub url: String,
    pub seen: Arc<Mutex<Vec<Seen>>>,
}

/// `answer` gives status, extra headers, body and how long to wait first.
pub async fn stub<F>(answer: F) -> Stub
where
    F: Fn(&Seen) -> (u16, String, String, u64) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (log, answer) = (seen.clone(), Arc::new(answer));
    tokio::spawn(async move {
        while let Ok((mut c, _)) = listener.accept().await {
            let (log, answer) = (log.clone(), answer.clone());
            tokio::spawn(async move {
                let mut got = Vec::new();
                let mut buf = [0; 8192];
                let one = loop {
                    let Ok(k @ 1..) = c.read(&mut buf).await else { return };
                    got.extend_from_slice(&buf[..k]);
                    let text = String::from_utf8_lossy(&got).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let need = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if body.len() >= need {
                        break Seen { line: head.lines().next().unwrap().into(), head: head.to_ascii_lowercase(), body: body.into() };
                    }
                };
                let (status, headers, body, wait) = answer(&one);
                log.lock().unwrap().push(one);
                tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                let _ = c.write_all(format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n{headers}\r\n{body}", body.len()).as_bytes()).await;
            });
        }
    });
    Stub { url, seen }
}
