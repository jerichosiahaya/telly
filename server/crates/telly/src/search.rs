//! YouTube search through the box's own `curl`, with the API key the YouTube add-on already holds.
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::{io::AsyncWriteExt, process::Command};

const ENDPOINT: &str = "https://www.googleapis.com/youtube/v3/search";

/// The key from the add-on's settings.xml. Only key characters are accepted, so it
/// cannot break out of the curl config it is written into.
pub fn api_key(settings_xml: &str) -> Option<&str> {
    let (_, rest) = settings_xml.split_once(r#"<setting id="youtube.api.key""#)?;
    let key = rest.split_once('>')?.1.split_once('<')?.0.trim();
    let valid = !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(key)
}

/// Passed on stdin: a command-line argument would show the key in `ps`.
fn curl_config(key: &str, query: &str) -> String {
    let params = [("part", "snippet"), ("type", "video"), ("maxResults", "12"), ("q", query), ("key", key)];
    let url = url::Url::parse_with_params(ENDPOINT, params).expect("constant URL");
    format!("url = \"{url}\"\n")
}

/// `[{id, title, channel}]`. Titles keep YouTube's HTML entities; the page decodes them.
fn results(reply: &[u8]) -> Result<Vec<Value>, String> {
    let reply: Value = serde_json::from_slice(reply).map_err(|_| "reply was not JSON".to_string())?;
    let Some(items) = reply["items"].as_array() else {
        let reason = reply["error"]["errors"][0]["reason"].as_str().unwrap_or("no results field");
        return Err(reason.to_string());
    };
    Ok(items
        .iter()
        .filter(|item| item["id"]["videoId"].is_string())
        .map(|item| {
            json!({
                "id": item["id"]["videoId"],
                "title": item["snippet"]["title"],
                "channel": item["snippet"]["channelTitle"],
            })
        })
        .collect())
}

pub async fn search(key: &str, query: &str) -> Result<Vec<Value>, String> {
    let mut curl = Command::new("curl")
        .args(["--silent", "--max-time", "15", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    let mut stdin = curl.stdin.take().expect("piped");
    stdin.write_all(curl_config(key, query).as_bytes()).await.map_err(|e| format!("curl: {e}"))?;
    drop(stdin);
    let output = curl.wait_with_output().await.map_err(|e| format!("curl: {e}"))?;
    if !output.status.success() {
        return Err(format!("curl failed: {}", output.status));
    }
    results(&output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_key() {
        let xml = |v: &str| format!("<settings><setting id=\"youtube.api.key\">{v}</setting></settings>");
        assert_eq!(api_key(&xml("Ab_1-2")), Some("Ab_1-2"));
        assert_eq!(api_key(&xml("")), None);
        assert_eq!(api_key(&xml("a\"\nurl = x")), None);
        assert_eq!(api_key("<settings/>"), None);
    }

    #[test]
    fn query_cannot_escape_the_curl_config() {
        let config = curl_config("K", "a\"\nurl = file:///etc/passwd &key=x");
        assert_eq!(config.lines().count(), 1);
        assert_eq!(config.matches('"').count(), 2);
        assert!(config.contains("q=a%22%0Aurl") && config.contains("%26key%3Dx&key=K\""), "{config}");
    }

    #[test]
    fn parses_replies() {
        let reply = br#"{"items":[{"id":{"videoId":"dQw4w9WgXcQ"},"snippet":{"title":"T","channelTitle":"C"}},{"id":{"channelId":"x"}}]}"#;
        assert_eq!(results(reply).unwrap(), [json!({"id": "dQw4w9WgXcQ", "title": "T", "channel": "C"})]);
        let quota = br#"{"error":{"errors":[{"reason":"quotaExceeded"}]}}"#;
        assert_eq!(results(quota), Err("quotaExceeded".to_string()));
    }
}
