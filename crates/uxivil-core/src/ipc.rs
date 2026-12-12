
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

pub fn socket_path() -> PathBuf {
    crate::config::runtime_dir().join("uxivil.sock")
}

pub fn listen() -> mpsc::Receiver<String> {
    listen_at(socket_path())
}

pub fn listen_at(path: PathBuf) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel(16);
    tokio::spawn(async move {
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = UnixListener::bind(&path) else {
            tracing::warn!(?path, "cannot bind control socket");
            return;
        };
        loop {
            let Ok((stream, _)) = listener.accept().await else { break };
            let tx = tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let line = line.trim().to_string();
                    if !line.is_empty() && tx.send(line).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    rx
}

pub async fn send(cmd: &str) -> Result<(), String> {
    send_to(&socket_path(), cmd).await
}

pub async fn send_to(path: &std::path::Path, cmd: &str) -> Result<(), String> {
    let mut s = UnixStream::connect(path).await.map_err(|e| format!("uxivil is not running ({e})"))?;
    s.write_all(format!("{cmd}\n").as_bytes()).await.map_err(|e| e.to_string())?;
    s.shutdown().await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn spare_path() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!("uxivil-ipc-{}-{n}.sock", std::process::id()))
    }

    async fn heard(rx: &mut mpsc::Receiver<String>) -> Option<String> {
        tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.ok().flatten()
    }

    #[tokio::test]
    async fn a_line_written_to_the_socket_arrives_as_a_command() {
        let path = spare_path();
        let mut rx = listen_at(path.clone());
        tokio::time::sleep(Duration::from_millis(50)).await;
        send_to(&path, "toggle").await.expect("the socket is listening");
        assert_eq!(heard(&mut rx).await.as_deref(), Some("toggle"));
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn several_lines_on_one_connection_all_arrive_in_order_and_blank_ones_do_not() {
        let path = spare_path();
        let mut rx = listen_at(path.clone());
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut s = UnixStream::connect(&path).await.expect("the socket is listening");
        s.write_all(b"  open apps  \n\n\ntimer 25\n").await.expect("the lines go out");
        s.shutdown().await.expect("and the connection closes");
        assert_eq!(heard(&mut rx).await.as_deref(), Some("open apps"), "the words arrive without the spaces around them");
        assert_eq!(heard(&mut rx).await.as_deref(), Some("timer 25"), "a blank line is not a command");
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn a_socket_nobody_is_listening_on_says_so_rather_than_hanging() {
        let err = send_to(&spare_path(), "toggle").await.expect_err("there is nothing there");
        assert!(err.contains("uxivil is not running"), "{err}");
    }

    #[tokio::test]
    async fn a_second_shell_takes_the_socket_over_rather_than_refusing_to_start() {
        let path = spare_path();
        let mut first = listen_at(path.clone());
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut second = listen_at(path.clone());
        tokio::time::sleep(Duration::from_millis(50)).await;
        send_to(&path, "toggle").await.expect("the socket is listening");
        assert_eq!(heard(&mut second).await.as_deref(), Some("toggle"), "the one that bound last is the one that hears");
        assert_eq!(tokio::time::timeout(Duration::from_millis(200), first.recv()).await.ok().flatten(), None);
        let _ = std::fs::remove_file(&path);
    }
}
