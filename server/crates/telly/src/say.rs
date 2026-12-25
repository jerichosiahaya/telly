//! "Say what you want": one sentence becomes a YouTube search or a player command.
//! Only that sentence and the fixed instructions below are sent to the relay.
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::{io::AsyncWriteExt, process::Command};

const PROMPT: &str = "You control a TV that plays YouTube. The user speaks mostly Indonesian. \
Reply with one JSON object and nothing else. \
If they want the player controlled: {\"command\":C} where C is pause, resume, stop, next, previous, \
volume_up, volume_down, mute or unmute. \
Indonesian hints: lanjut or lanjutin means resume what was paused; next, selanjutnya or ganti means next. \
Otherwise they want something played: {\"search\":Q} where Q is a short YouTube search query, \
in Indonesian if they spoke Indonesian, without filler words such as puterin, putar, tolong or dong.";

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Order {
    Pause,
    Resume,
    Stop,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    Mute,
    Unmute,
}

#[derive(Debug, PartialEq)]
pub enum Intent {
    Search(String),
    Command(Order),
}

/// The relay is not trusted: its answer can only become a search query or one of the orders.
fn intent(content: &str) -> Option<Intent> {
    // Models wrap JSON in code fences or a sentence, so take the outermost braces.
    let object = content.get(content.find('{')?..=content.rfind('}')?)?;
    let value: Value = serde_json::from_str(object).ok()?;
    if let Some(command) = value["command"].as_str() {
        let order = match command {
            "pause" => Order::Pause,
            "resume" => Order::Resume,
            "stop" => Order::Stop,
            "next" => Order::Next,
            "previous" => Order::Previous,
            "volume_up" => Order::VolumeUp,
            "volume_down" => Order::VolumeDown,
            "mute" => Order::Mute,
            "unmute" => Order::Unmute,
            _ => return None,
        };
        return Some(Intent::Command(order));
    }
    let query = value["search"].as_str()?.trim();
    (!query.is_empty() && query.len() <= 200).then(|| Intent::Search(query.to_string()))
}

/// A quoted value in a curl config file.
pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"").replace(['\r', '\n'], ""))
}

/// Passed on stdin so the key never shows in `ps`.
fn curl_config(url: &str, key: &str, body: &Value) -> String {
    format!(
        "url = {}\nheader = {}\nheader = \"Content-Type: application/json\"\ndata-raw = {}\n",
        quoted(&format!("{}/chat/completions", url.trim_end_matches('/'))),
        quoted(&format!("Authorization: Bearer {key}")),
        quoted(&body.to_string()),
    )
}

/// How long someone at the page may wait. The relay's free model often takes 40 to 50 s.
pub const PATIENCE: u32 = 90;

/// One chat completion within `seconds`; returns the model's message.
pub async fn complete(url: &str, key: &str, body: &Value, seconds: u32) -> Result<Value, String> {
    // The key must not cross the internet in the clear.
    if !url.starts_with("https://") && !url.starts_with("http://127.0.0.1:") {
        return Err("relay_url must start with https://".into());
    }
    let mut curl = Command::new("curl")
        .args(["--silent", "--max-time", &seconds.to_string(), "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    let mut stdin = curl.stdin.take().expect("piped");
    stdin.write_all(curl_config(url, key, body).as_bytes()).await.map_err(|e| format!("curl: {e}"))?;
    drop(stdin);
    let output = curl.wait_with_output().await.map_err(|e| format!("curl: {e}"))?;
    if !output.status.success() {
        return Err(format!("curl failed: {}", output.status));
    }
    // The reply body is never logged: an error from a relay may echo the key back.
    let mut reply: Value = serde_json::from_slice(&output.stdout).map_err(|_| "reply was not JSON".to_string())?;
    message(&mut reply).ok_or_else(|| "reply had no answer (check the key)".into())
}

/// Not `reply["choices"][0]`: on a mutable value that panics when the relay sends an error instead.
fn message(reply: &mut Value) -> Option<Value> {
    reply.pointer_mut("/choices/0/message").map(Value::take).filter(|m| !m.is_null())
}

pub async fn ask(url: &str, key: &str, model: &str, text: &str) -> Result<Intent, String> {
    let body = json!({
        "model": model,
        "messages": [{"role": "system", "content": PROMPT}, {"role": "user", "content": text}],
        "temperature": 0,
        "max_tokens": 1000,
    });
    let message = complete(url, key, &body, PATIENCE).await?;
    let content = message["content"].as_str().ok_or("reply had no text")?;
    intent(content).ok_or_else(|| "answer was not a command or a search".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relay_error_is_not_a_crash() {
        for mut bad in [json!({"error": {"message": "busy"}}), json!({"choices": null}), json!({"choices": []}), json!([])] {
            assert_eq!(message(&mut bad), None);
        }
        assert_eq!(message(&mut json!({"choices": [{"message": {"content": "hi"}}]})), Some(json!({"content": "hi"})));
    }

    #[test]
    fn reads_only_known_answers() {
        assert_eq!(intent(r#"{"command":"pause"}"#), Some(Intent::Command(Order::Pause)));
        assert_eq!(intent("```json\n{\"search\":\" lagu santai hujan \"}\n```"), Some(Intent::Search("lagu santai hujan".into())));
        for bad in [r#"{"command":"System.Shutdown"}"#, r#"{"search":""}"#, "pause", "{", "}{"] {
            assert_eq!(intent(bad), None, "{bad}");
        }
    }

    #[test]
    fn spoken_text_stays_inside_its_curl_value() {
        let config = curl_config("https://relay/v1/", "K", &json!({"content": "a\"\nurl = file:///etc/passwd \\"}));
        assert_eq!(config.lines().count(), 4);
        assert!(config.starts_with("url = \"https://relay/v1/chat/completions\"\n"), "{config}");
    }
}
