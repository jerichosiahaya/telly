mod search;

use axum::{
    extract::{ConnectInfo, DefaultBodyLimit, Request, State},
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE, HOST},
        HeaderMap, StatusCode,
    },
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    token: String,
    #[serde(default = "default_bind")]
    bind: SocketAddr,
    #[serde(default = "default_kodi")]
    kodi: String,
    #[serde(default = "default_youtube_settings")]
    youtube_settings: String,
}

fn default_youtube_settings() -> String {
    "/storage/.kodi/userdata/addon_data/plugin.video.youtube/settings.xml".into()
}

fn default_bind() -> SocketAddr {
    SocketAddr::from(([0, 0, 0, 0], 8765))
}

fn default_kodi() -> String {
    "127.0.0.1:9090".into()
}

struct App {
    config: Config,
    last_send: Mutex<Option<Instant>>,
    last_search: Mutex<Option<Instant>>,
}

const SEND_GAP: Duration = Duration::from_secs(1);

fn router(config: Config) -> Router {
    let app = Arc::new(App { config, last_send: Mutex::new(None), last_search: Mutex::new(None) });
    Router::new()
        .route("/api/send", post(send))
        .route_layer(middleware::from_fn_with_state(app.clone(), auth))
        .route("/healthz", get(healthz))
        .route("/", get(|| async { Html(include_str!("../../../web/index.html")) }))
        .route("/web/send", post(web_send))
        .route("/web/search", post(web_search))
        .layer(middleware::from_fn(lan_only))
        .layer(DefaultBodyLimit::max(4 * 1024))
        .with_state(app)
}

fn is_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback(),
    }
}

async fn lan_only(ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request, next: Next) -> Response {
    if !is_local(peer.ip()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

// Compares every byte so the response time doesn't leak how much of the token matched.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn auth(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.as_bytes().strip_prefix(b"Bearer "));
    if !given.is_some_and(|t| same(t, app.config.token.as_bytes())) {
        return (StatusCode::UNAUTHORIZED, "Wrong or missing token\n").into_response();
    }
    next.run(request).await
}

fn too_soon(last: &Mutex<Option<Instant>>) -> bool {
    let mut last = last.lock().unwrap();
    if last.is_some_and(|at| at.elapsed() < SEND_GAP) {
        return true;
    }
    *last = Some(Instant::now());
    false
}

/// Accepts `{"text": "..."}` (or "url"), or the shared text as the whole body,
/// so the phone never has to JSON-escape what it was given.
fn shared_text(body: &str) -> String {
    let json: Option<serde_json::Value> = serde_json::from_str(body).ok();
    let field = |name| json.as_ref()?.get(name)?.as_str();
    field("text").or_else(|| field("url")).unwrap_or(body).to_string()
}

async fn send(State(app): State<Arc<App>>, body: String) -> (StatusCode, String) {
    let Some(id) = telly_resolver::resolve(&shared_text(&body)) else {
        return (StatusCode::UNPROCESSABLE_ENTITY, "No YouTube video link found\n".into());
    };
    if too_soon(&app.last_send) {
        return (StatusCode::TOO_MANY_REQUESTS, "Too fast, try again\n".into());
    }
    match telly_kodi::play_youtube(&app.config.kodi, &id).await {
        Ok(()) => {
            println!("play {id}");
            (StatusCode::OK, "Sent to TV\n".into())
        }
        Err(e) => {
            eprintln!("play {id} failed: {e}");
            (StatusCode::BAD_GATEWAY, "Kodi is not responding\n".into())
        }
    }
}

/// True for the address people type at home: an IP, or a bare or `.local` name.
fn is_home_host(host: &str) -> bool {
    if host.parse::<SocketAddr>().is_ok() || host.parse::<IpAddr>().is_ok() {
        return true;
    }
    let name = host.split(':').next().unwrap_or_default();
    !name.is_empty() && (!name.contains('.') || name.ends_with(".local"))
}

/// Guards the token-free page endpoints. Without these two checks any website opened at
/// home could drive the TV or spend the API quota: a JSON content type forces a CORS preflight, which is never
/// granted, and the Host check stops a public domain re-pointed at the box.
fn from_page(headers: &HeaderMap) -> Result<(), (StatusCode, String)> {
    let header = |name| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !is_home_host(header(HOST)) {
        return Err((StatusCode::FORBIDDEN, "Open this page by the box's IP address\n".into()));
    }
    if header(CONTENT_TYPE) != "application/json" {
        return Err((StatusCode::UNSUPPORTED_MEDIA_TYPE, "Expected application/json\n".into()));
    }
    Ok(())
}

async fn web_send(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> (StatusCode, String) {
    match from_page(&headers) {
        Ok(()) => send(State(app), body).await,
        Err(refused) => refused,
    }
}

async fn web_search(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> Response {
    if let Err(refused) = from_page(&headers) {
        return refused.into_response();
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let query = body["q"].as_str().unwrap_or_default().trim();
    if query.is_empty() || query.len() > 200 {
        return (StatusCode::UNPROCESSABLE_ENTITY, "Type something shorter to search\n").into_response();
    }
    // Read on every search, so a key changed in the add-on applies at once.
    let settings = std::fs::read_to_string(&app.config.youtube_settings).unwrap_or_default();
    let Some(key) = search::api_key(&settings) else {
        return (StatusCode::SERVICE_UNAVAILABLE, "No API key in the YouTube add-on\n").into_response();
    };
    if too_soon(&app.last_search) {
        return (StatusCode::TOO_MANY_REQUESTS, "Too fast, try again\n").into_response();
    }
    match search::search(key, query).await {
        Ok(results) => Json(results).into_response(),
        Err(e) => {
            eprintln!("search failed: {e}");
            (StatusCode::BAD_GATEWAY, "YouTube search failed\n").into_response()
        }
    }
}

async fn healthz(State(app): State<Arc<App>>) -> (StatusCode, &'static str) {
    match telly_kodi::ping(&app.config.kodi).await {
        Ok(()) => (StatusCode::OK, "ok\n"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "Kodi unreachable\n"),
    }
}

fn load_config(path: &str) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    // The parse error is not printed in full: it would quote the line holding the token.
    let config: Config = toml::from_str(&text).map_err(|e| format!("{path}: {}", e.message()))?;
    if config.token.len() < 32 {
        return Err(format!("{path}: token must be at least 32 characters"));
    }
    Ok(config)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--version"] => {
            println!("telly {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH);
            return Ok(());
        }
        ["--config", path] => path,
        _ => return Err("usage: telly --config <file> | --version".into()),
    };
    let config = load_config(path)?;
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    println!("listening on {}, Kodi at {}", config.bind, config.kodi);
    let service = router(config).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::mpsc,
    };

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    /// Records each request, sends a notification first, then the reply.
    async fn fake_kodi() -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0; 1024];
                let n = stream.read(&mut buf).await.unwrap();
                tx.send(String::from_utf8_lossy(&buf[..n]).into_owned()).unwrap();
                let reply = r#"{"jsonrpc":"2.0","method":"Player.OnPlay"}{"id":1,"jsonrpc":"2.0","result":"OK"}"#;
                stream.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        (addr, rx)
    }

    async fn daemon(kodi: String) -> SocketAddr {
        let config = Config { token: TOKEN.into(), bind: default_bind(), kodi, youtube_settings: "/nonexistent".into() };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let service = router(config).into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        addr
    }

    async fn post(addr: SocketAddr, token: &str, body: &str) -> u16 {
        let request = format!(
            "POST /api/send HTTP/1.1\r\nHost: t\r\nConnection: close\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = Vec::new();
        let _ = stream.read_to_end(&mut response).await;
        String::from_utf8_lossy(&response)[9..12].parse().unwrap()
    }

    #[tokio::test]
    async fn send_flow() {
        let (kodi, mut calls) = fake_kodi().await;
        let addr = daemon(kodi).await;
        assert_eq!(post(addr, "wrong", "https://youtu.be/dQw4w9WgXcQ").await, 401);
        assert_eq!(post(addr, TOKEN, "no link here").await, 422);
        assert_eq!(post(addr, TOKEN, &"x".repeat(5000)).await, 413);
        assert!(calls.try_recv().is_err(), "rejected requests must not reach Kodi");
        assert_eq!(post(addr, TOKEN, r#"{"text":"Look https://youtu.be/dQw4w9WgXcQ"}"#).await, 200);
        let call = calls.recv().await.unwrap();
        assert!(call.contains("plugin://plugin.video.youtube/play/?video_id=dQw4w9WgXcQ"), "{call}");
        assert_eq!(post(addr, TOKEN, "https://youtu.be/dQw4w9WgXcQ").await, 429);
    }

    #[tokio::test]
    async fn kodi_down_is_502() {
        let addr = daemon("127.0.0.1:1".into()).await;
        assert_eq!(post(addr, TOKEN, "https://youtu.be/dQw4w9WgXcQ").await, 502);
    }

    async fn request(addr: SocketAddr, head: &str, body: &str) -> String {
        let request = format!("{head}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = Vec::new();
        let _ = stream.read_to_end(&mut response).await;
        String::from_utf8_lossy(&response).into_owned()
    }

    #[tokio::test]
    async fn web_page_needs_no_token_but_refuses_other_sites() {
        let (kodi, mut calls) = fake_kodi().await;
        let addr = daemon(kodi).await;
        let page = request(addr, "GET / HTTP/1.1\r\nHost: t", "").await;
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("Play on TV"), "{page}");
        let body = r#"{"text":"https://youtu.be/dQw4w9WgXcQ"}"#;
        let send = |host: &str, kind: &str| {
            format!("POST /web/send HTTP/1.1\r\nHost: {host}\r\nContent-Type: {kind}")
        };
        // A plain cross-site form or fetch, and a rebound public domain.
        let cross = request(addr, &send("192.168.1.2:8765", "text/plain"), body).await;
        assert!(cross.starts_with("HTTP/1.1 415"), "{cross}");
        let rebound = request(addr, &send("evil.example.com:8765", "application/json"), body).await;
        assert!(rebound.starts_with("HTTP/1.1 403"), "{rebound}");
        assert!(calls.try_recv().is_err(), "rejected requests must not reach Kodi");
        let ok = request(addr, &send("192.168.1.2:8765", "application/json"), body).await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(calls.recv().await.unwrap().contains("video_id=dQw4w9WgXcQ"));
    }

    #[tokio::test]
    async fn search_is_guarded_and_needs_a_key() {
        let addr = daemon("127.0.0.1:1".into()).await;
        let search = |host: &str, kind: &str| {
            format!("POST /web/search HTTP/1.1\r\nHost: {host}\r\nContent-Type: {kind}")
        };
        let body = r#"{"q":"sintel"}"#;
        for (host, kind, text, status) in [
            ("t", "text/plain", body, "415"),
            ("evil.example.com", "application/json", body, "403"),
            ("t", "application/json", r#"{"q":"  "}"#, "422"),
            ("t", "application/json", body, "503"),
        ] {
            let reply = request(addr, &search(host, kind), text).await;
            assert!(reply.starts_with(&format!("HTTP/1.1 {status}")), "{reply}");
        }
    }

    #[test]
    fn only_local_peers() {
        for (ip, local) in [("192.168.1.20", true), ("10.0.0.1", true), ("127.0.0.1", true), ("8.8.8.8", false), ("100.64.0.1", false)] {
            assert_eq!(is_local(ip.parse().unwrap()), local, "{ip}");
        }
    }
}
