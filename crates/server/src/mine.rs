//! The owner's own YouTube lists, read through Composio's MCP endpoint with the box's `curl`.
//! Read-only tools. Nothing fetched here is sent to the relay.
use crate::say;
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::{io::AsyncWriteExt, process::Command};

/// `[{id, title, channel}]` for videos; lists also carry `kind: "list"` and `from`.
/// Without `id`: the liked videos, or the playlists or subscribed channels. With it: that list's videos.
pub async fn fetch(url: &str, key: &str, from: &str, id: Option<&str>) -> Result<Vec<Value>, String> {
    let valid = |id: &str| !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    // shortcut: first page only; follow nextPageToken if someone's lists outgrow it.
    let (tool, args) = match (from, id) {
        ("liked", None) => ("YOUTUBE_LIST_RATED_VIDEOS", json!({"rating": "like", "part": "snippet", "max_results": 25})),
        ("playlists", None) => ("YOUTUBE_LIST_USER_PLAYLISTS", json!({"part": "snippet,contentDetails", "maxResults": 50})),
        ("subscriptions", None) => ("YOUTUBE_LIST_USER_SUBSCRIPTIONS", json!({"part": "snippet", "maxResults": 50})),
        ("playlists" | "subscriptions", Some(id)) if valid(id) => {
            ("YOUTUBE_LIST_PLAYLIST_ITEMS", json!({"playlistId": id, "part": "snippet", "maxResults": 25}))
        }
        _ => return Err("no such list".into()),
    };
    let reply = call(url, key, tool, args).await?;
    Ok(items(from, id.is_some(), &reply))
}

fn items(from: &str, inside: bool, reply: &[Value]) -> Vec<Value> {
    reply
        .iter()
        .filter_map(|item| {
            let s = &item["snippet"];
            let title = s["title"].as_str()?;
            if inside {
                // Deleted and private videos have no owner; skip them.
                let channel = s["videoOwnerChannelTitle"].as_str()?;
                return Some(json!({"id": s["resourceId"]["videoId"].as_str()?, "title": title, "channel": channel}));
            }
            let list = |id: String, about: String| json!({"kind": "list", "from": from, "id": id, "title": title, "channel": about});
            match from {
                "liked" => Some(json!({"id": item["id"].as_str()?, "title": title, "channel": s["channelTitle"]})),
                "playlists" => {
                    let count = item["contentDetails"]["itemCount"].as_u64().map_or(String::new(), |n| format!("{n} videos"));
                    Some(list(item["id"].as_str()?.into(), count))
                }
                // A channel's uploads are the playlist with the same id, starting UU.
                _ => Some(list(format!("UU{}", s["resourceId"]["channelId"].as_str()?.strip_prefix("UC")?), "Latest videos".into())),
            }
        })
        .collect()
}

/// One POST. Returns the response headers and body.
async fn post(url: &str, key: &str, session: Option<&str>, body: &Value) -> Result<(String, String), String> {
    if !url.starts_with("https://") && !url.starts_with("http://127.0.0.1:") {
        return Err("composio_url must start with https://".into());
    }
    let header = |h: String| format!("header = {}\n", say::quoted(&h));
    let mut config = format!("url = {}\ninclude\ndata-raw = {}\n", say::quoted(url), say::quoted(&body.to_string()));
    config += &header(format!("x-consumer-api-key: {key}"));
    config += &header("Content-Type: application/json".into());
    config += &header("Accept: application/json, text/event-stream".into());
    if let Some(session) = session {
        config += &header(format!("Mcp-Session-Id: {session}"));
    }
    let mut curl = Command::new("curl")
        .args(["--silent", "--max-time", "30", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    let mut stdin = curl.stdin.take().expect("piped");
    stdin.write_all(config.as_bytes()).await.map_err(|e| format!("curl: {e}"))?;
    drop(stdin);
    let output = curl.wait_with_output().await.map_err(|e| format!("curl: {e}"))?;
    if !output.status.success() {
        return Err(format!("curl failed: {}", output.status));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("no reply")?;
    let status = head.split_whitespace().nth(1).unwrap_or_default();
    if !status.starts_with('2') {
        return Err(format!("Composio answered {status}"));
    }
    Ok((head.to_string(), body.to_string()))
}

/// Runs one Composio tool and returns the YouTube reply's `items`.
async fn call(url: &str, key: &str, tool: &str, arguments: Value) -> Result<Vec<Value>, String> {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params":
        {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "telly", "version": env!("CARGO_PKG_VERSION")}}});
    let (head, _) = post(url, key, None, &hello).await?;
    let session = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("mcp-session-id").then(|| value.trim().to_string())
    });
    if session.is_some() {
        post(url, key, session.as_deref(), &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await?;
    }
    let request = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "COMPOSIO_MULTI_EXECUTE_TOOL",
        "arguments": {"sync_response_to_workbench": false, "tools": [{"tool_slug": tool, "arguments": arguments}]}}});
    let (_, body) = post(url, key, session.as_deref(), &request).await?;
    unwrap(&body)
}

/// The reply is JSON or an event stream; the tool's result is JSON text inside it.
fn unwrap(body: &str) -> Result<Vec<Value>, String> {
    let json = |text: &str| serde_json::from_str::<Value>(text).ok();
    let message = json(body)
        .or_else(|| body.lines().filter_map(|l| json(l.strip_prefix("data:")?.trim())).find(|m| m["id"] == 2))
        .ok_or("reply was not JSON")?;
    let text = message["result"]["content"][0]["text"].as_str().ok_or("tool call refused")?;
    let result = json(text).ok_or("tool reply was not JSON")?;
    let response = &result["data"]["results"][0]["response"];
    match response["data"]["items"].as_array() {
        Some(items) => Ok(items.clone()),
        None if text.contains("quotaExceeded") => Err("quotaExceeded".into()),
        None => Err("no items in Composio's reply; is YouTube still connected?".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_lists_and_videos() {
        let channel = json!({"snippet": {"title": "C", "resourceId": {"channelId": "UCabc"}}});
        assert_eq!(items("subscriptions", false, &[channel])[0]["id"], "UUabc");
        let gone = json!({"snippet": {"title": "Deleted video", "resourceId": {"videoId": "x"}}});
        assert!(items("playlists", true, &[gone]).is_empty());
        let quota = json!({"result": {"content": [{"text": "{\"error\":\"quotaExceeded\"}"}]}});
        assert_eq!(unwrap(&quota.to_string()), Err("quotaExceeded".to_string()));
    }
}
