//! Kodi JSON-RPC over the raw TCP port (9090). One connection per call, so a Kodi
//! restart needs no reconnect logic. Player events (milestone 3) will need a kept-open one.
use serde_json::{json, Deserializer, Value};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REPLY: usize = 64 * 1024;

pub async fn call(addr: &str, method: &str, params: Value) -> io::Result<Value> {
    timeout(TIMEOUT, async {
        let mut stream = TcpStream::connect(addr).await?;
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        stream.write_all(request.to_string().as_bytes()).await?;
        let mut buf = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            let n = stream.read(&mut chunk).await?;
            if n == 0 || buf.len() > MAX_REPLY {
                return Err(io::Error::other("Kodi closed the connection without a reply"));
            }
            buf.extend_from_slice(&chunk[..n]);
            // Replies are bare concatenated JSON, and notifications can arrive first.
            for value in Deserializer::from_slice(&buf).into_iter::<Value>() {
                let Ok(mut value) = value else { break };
                if value["id"] == 1 {
                    return match value.get("error") {
                        Some(e) => Err(io::Error::other(format!("Kodi error: {e}"))),
                        None => Ok(value["result"].take()),
                    };
                }
            }
        }
    })
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Kodi did not answer"))?
}

pub async fn ping(addr: &str) -> io::Result<()> {
    call(addr, "JSONRPC.Ping", json!({})).await.map(drop)
}

pub fn youtube_path(video_id: &str) -> String {
    format!("plugin://plugin.video.youtube/play/?video_id={video_id}")
}

/// Plays the videos in order, through Kodi's playlist: opening a bare link would wipe
/// the related video that the YouTube add-on lines up for autoplay.
pub async fn play_youtube(addr: &str, video_ids: &[String]) -> io::Result<()> {
    let items: Vec<Value> = video_ids.iter().map(|id| json!({"file": youtube_path(id)})).collect();
    call(addr, "Playlist.Clear", json!({"playlistid": 1})).await?;
    call(addr, "Playlist.Add", json!({"playlistid": 1, "item": items})).await?;
    call(addr, "Player.Open", json!({"item": {"playlistid": 1, "position": 0}})).await.map(drop)
}
