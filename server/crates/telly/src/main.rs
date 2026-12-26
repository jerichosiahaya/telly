mod chat;
mod mine;
mod say;
mod search;
mod trivia;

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
use serde_json::json;
use std::{
    net::{IpAddr, SocketAddr},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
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
    #[serde(default = "default_relay_url")]
    relay_url: String,
    /// Empty means no relay: spoken text is searched as it is.
    #[serde(default)]
    relay_key: String,
    #[serde(default = "default_relay_model")]
    relay_model: String,
    /// Composio consumer key, for the owner's own playlists. Empty hides that part.
    #[serde(default)]
    composio_key: String,
    #[serde(default = "default_composio_url")]
    composio_url: String,
    /// Where the trivia questions wait.
    #[serde(default = "default_trivia_file")]
    trivia_file: String,
}

fn default_trivia_file() -> String {
    "/storage/telly/trivia.json".into()
}

fn default_composio_url() -> String {
    "https://connect.composio.dev/mcp".into()
}

fn default_relay_url() -> String {
    "https://100milionseek.top/v1".into()
}

fn default_relay_model() -> String {
    "deepseek-v4.1-flash-free".into()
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
    last_say: Mutex<Option<Instant>>,
    /// The videos of the last spoken search and the one playing, for "next" and "previous".
    queue: Mutex<(Vec<String>, usize)>,
    /// What people queued or played as a list. Anything else in Kodi's playlist is autoplay's.
    picked: Mutex<Vec<String>>,
    trivia: Shelf,
    emoji: Shelf,
}

/// The questions of one quiz game, their file, and whether more are being written.
struct Shelf {
    store: Mutex<trivia::Store>,
    file: String,
    writing: AtomicBool,
}

impl Shelf {
    fn open(file: String) -> Self {
        Shelf { store: Mutex::new(trivia::Store::load(&file)), file, writing: AtomicBool::new(false) }
    }
}

const SEND_GAP: Duration = Duration::from_secs(1);

impl App {
    fn new(config: Config) -> Self {
        App {
            trivia: Shelf::open(config.trivia_file.clone()),
            emoji: Shelf::open(format!("{}.emoji", config.trivia_file)),
            config,
            last_send: Mutex::new(None),
            last_search: Mutex::new(None),
            last_say: Mutex::new(None),
            queue: Mutex::default(),
            picked: Mutex::default(),
        }
    }
}

fn router(config: Config) -> Router {
    let app = Arc::new(App::new(config));
    Router::new()
        .route("/api/send", post(send))
        .route_layer(middleware::from_fn_with_state(app.clone(), auth))
        .route("/healthz", get(healthz))
        .route("/", get(|| async { Html(include_str!("../../../web/index.html")) }))
        .route("/icon.svg", get(|| async { ([(CONTENT_TYPE, "image/svg+xml")], include_str!("../../../web/icon.svg")) }))
        .route("/web/features", get(web_features))
        .route("/web/mine", post(web_mine))
        .route("/web/send", post(web_send))
        .route("/web/search", post(web_search))
        .route("/web/say", post(web_say))
        .route("/web/control", post(web_control))
        .route("/web/type", post(web_type))
        .route("/web/trivia", post(web_trivia))
        .route("/web/chat", post(web_chat).layer(DefaultBodyLimit::max(16 * 1024)))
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
    match telly_kodi::play_youtube(&app.config.kodi, std::slice::from_ref(&id)).await {
        Ok(()) => {
            // Something picked by hand ends the spoken search.
            app.queue.lock().unwrap().0.clear();
            app.picked.lock().unwrap().clear();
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
    if too_soon(&app.last_search) {
        return (StatusCode::TOO_MANY_REQUESTS, "Too fast, try again\n").into_response();
    }
    match youtube(&app, query).await {
        Ok(results) => Json(results).into_response(),
        Err(failed) => failed.into_response(),
    }
}

async fn youtube(app: &App, query: &str) -> Result<Vec<serde_json::Value>, (StatusCode, String)> {
    // Read on every search, so a key changed in the add-on applies at once.
    let settings = std::fs::read_to_string(&app.config.youtube_settings).unwrap_or_default();
    let Some(key) = search::api_key(&settings) else {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "No API key in the YouTube add-on\n".into()));
    };
    search::search(key, query).await.map_err(|e| {
        eprintln!("search failed: {e}");
        (StatusCode::BAD_GATEWAY, "YouTube search failed\n".into())
    })
}

async fn web_features(State(app): State<Arc<App>>) -> Json<serde_json::Value> {
    Json(json!({"mine": !app.config.composio_key.is_empty()}))
}

async fn mine_list(app: &App, from: &str, id: Option<&str>) -> Result<Vec<serde_json::Value>, (StatusCode, String)> {
    let config = &app.config;
    if config.composio_key.is_empty() {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Your lists need composio_key in telly.toml\n".into()));
    }
    mine::fetch(&config.composio_url, &config.composio_key, from, id).await.map_err(|e| {
        eprintln!("composio failed: {e}");
        let why = if e == "quotaExceeded" { "YouTube's quota for Composio is used up. Try again tomorrow\n" } else { "Couldn't read your YouTube lists\n" };
        (StatusCode::BAD_GATEWAY, why.into())
    })
}

/// Loads the videos into Kodi's playlist, so it carries on by itself.
async fn play_all(app: &App, videos: &[serde_json::Value]) -> (StatusCode, String) {
    let ids: Vec<String> = videos
        .iter()
        .filter_map(|v| telly_resolver::resolve(&format!("https://youtu.be/{}", v["id"].as_str()?)))
        .collect();
    if ids.is_empty() {
        return (StatusCode::NOT_FOUND, "Nothing to play there\n".into());
    }
    let count = ids.len();
    if let Err(e) = telly_kodi::play_youtube(&app.config.kodi, &ids).await {
        return kodi_down(e);
    }
    app.queue.lock().unwrap().0.clear();
    *app.picked.lock().unwrap() = ids;
    println!("play {count} videos");
    (StatusCode::OK, format!("Playing {count} videos\n"))
}

/// The page's "Mine" tab: `{from, id?}` lists, `{from, id?, play: true}` plays the whole list.
async fn web_mine(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> Response {
    if let Err(refused) = from_page(&headers) {
        return refused.into_response();
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    if too_soon(&app.last_search) {
        return (StatusCode::TOO_MANY_REQUESTS, "Too fast, try again\n").into_response();
    }
    let videos = match mine_list(&app, body["from"].as_str().unwrap_or_default(), body["id"].as_str()).await {
        Ok(found) => found,
        Err(failed) => return failed.into_response(),
    };
    if body["play"] == true {
        return play_all(&app, &videos).await.into_response();
    }
    Json(videos).into_response()
}

/// The chat's version: find the list by name, then show or play it. Returns a line and the rows to show.
async fn mine_chat(app: &App, from: &str, name: Option<&str>, play: bool) -> (String, Vec<serde_json::Value>) {
    let mut found = match mine_list(app, from, None).await {
        Ok(found) => found,
        Err(failed) => return (failed.1, Vec::new()),
    };
    if from != "liked" {
        let Some(name) = name else {
            return (format!("Your {from}. Which one?"), found);
        };
        let wanted = name.to_lowercase();
        let id = found.iter().find(|l| l["title"].as_str().is_some_and(|t| t.to_lowercase().contains(&wanted))).and_then(|l| l["id"].as_str());
        let Some(id) = id else {
            return (format!("I couldn't find \"{name}\" in your {from}. Here they are"), found);
        };
        let id = id.to_string();
        found = match mine_list(app, from, Some(&id)).await {
            Ok(videos) => videos,
            Err(failed) => return (failed.1, Vec::new()),
        };
    }
    if play {
        return (play_all(app, &found).await.1, Vec::new());
    }
    let line = if found.is_empty() { "Nothing there" } else { "" };
    (line.into(), found)
}

async fn web_say(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> (StatusCode, String) {
    if let Err(refused) = from_page(&headers) {
        return refused;
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let text = body["text"].as_str().unwrap_or_default().trim();
    if text.is_empty() || text.len() > 200 {
        return (StatusCode::UNPROCESSABLE_ENTITY, "Say something shorter\n".into());
    }
    if too_soon(&app.last_say) {
        return (StatusCode::TOO_MANY_REQUESTS, "Too fast, try again\n".into());
    }
    let config = &app.config;
    let intent = if config.relay_key.is_empty() {
        say::Intent::Search(text.to_string())
    } else {
        match say::ask(&config.relay_url, &config.relay_key, &config.relay_model, text).await {
            Ok(intent) => intent,
            Err(e) => {
                eprintln!("relay failed: {e}");
                return (StatusCode::BAD_GATEWAY, "The assistant didn't answer. Try again or use search\n".into());
            }
        }
    };
    match intent {
        say::Intent::Search(query) => play_top(&app, &query).await,
        say::Intent::Command(order) => command(&app, order).await,
    }
}

fn kodi_down(e: std::io::Error) -> (StatusCode, String) {
    eprintln!("Kodi: {e}");
    (StatusCode::BAD_GATEWAY, "Kodi is not responding\n".into())
}

/// The result ids for a query, best first, and the first one's title.
async fn hits(app: &App, query: &str) -> Result<(Vec<String>, String), (StatusCode, String)> {
    let results = youtube(app, query).await?;
    // Each id goes through the resolver, like a pasted link.
    let ids: Vec<String> = results
        .iter()
        .filter_map(|r| telly_resolver::resolve(&format!("https://youtu.be/{}", r["id"].as_str()?)))
        .collect();
    let Some(first) = ids.first() else {
        return Err((StatusCode::NOT_FOUND, "Nothing found\n".into()));
    };
    let title = results.iter().find(|r| r["id"] == first.as_str()).and_then(|r| r["title"].as_str());
    let title = title.unwrap_or(query).to_string();
    Ok((ids, title))
}

async fn play_top(app: &App, query: &str) -> (StatusCode, String) {
    let (ids, title) = match hits(app, query).await {
        Ok(found) => found,
        Err(failed) => return failed,
    };
    let first = &ids[0];
    if let Err(e) = telly_kodi::play_youtube(&app.config.kodi, &ids[..1]).await {
        return kodi_down(e);
    }
    println!("play {first}");
    let reply = format!("Playing: {title}\n");
    *app.queue.lock().unwrap() = (ids, 0);
    app.picked.lock().unwrap().clear();
    (StatusCode::OK, reply)
}

/// Adds to Kodi's video playlist, which whatever Telly or the add-on plays is already in:
/// after what is playing and what people picked before, but ahead of autoplay's own choice.
async fn enqueue(app: &App, id: &str) -> std::io::Result<()> {
    let kodi = app.config.kodi.as_str();
    let players = telly_kodi::call(kodi, "Player.GetActivePlayers", json!({})).await?;
    let Some(player) = players[0]["playerid"].as_i64() else {
        telly_kodi::play_youtube(kodi, &[id.to_string()]).await?;
        *app.picked.lock().unwrap() = vec![id.to_string()];
        return Ok(());
    };
    let now = telly_kodi::call(kodi, "Player.GetProperties", json!({"playerid": player, "properties": ["position"]})).await?;
    let next = now["position"].as_i64().unwrap_or(-1) + 1;
    let coming = telly_kodi::call(kodi, "Playlist.GetItems", json!({"playlistid": 1, "properties": ["file"], "limits": {"start": next}})).await?;
    let at = next as usize + picked_ahead(&coming["items"], &app.picked.lock().unwrap());
    let item = json!({"file": telly_kodi::youtube_path(id)});
    telly_kodi::call(kodi, "Playlist.Insert", json!({"playlistid": 1, "position": at, "item": item})).await?;
    app.picked.lock().unwrap().push(id.to_string());
    Ok(())
}

/// How many of the coming items end with the last one people picked.
fn picked_ahead(coming: &serde_json::Value, picked: &[String]) -> usize {
    let is_picked = |item: &serde_json::Value| picked.iter().any(|id| item["file"] == telly_kodi::youtube_path(id).as_str());
    coming.as_array().and_then(|items| items.iter().rposition(is_picked)).map_or(0, |last| last + 1)
}

/// Moves within Kodi's playlist if something was queued that way. False if there is nowhere to go.
async fn step_playlist(kodi: &str, order: say::Order) -> std::io::Result<bool> {
    let players = telly_kodi::call(kodi, "Player.GetActivePlayers", json!({})).await?;
    let Some(player) = players[0]["playerid"].as_i64() else {
        return Ok(false);
    };
    let now = telly_kodi::call(kodi, "Player.GetProperties", json!({"playerid": player, "properties": ["playlistid", "position"]})).await?;
    let (Some(list), Some(position)) = (now["playlistid"].as_i64(), now["position"].as_i64()) else {
        return Ok(false);
    };
    let size = telly_kodi::call(kodi, "Playlist.GetProperties", json!({"playlistid": list, "properties": ["size"]})).await?;
    let next = order == say::Order::Next;
    let there = if next { position + 1 < size["size"].as_i64().unwrap_or(0) } else { position > 0 };
    if position < 0 || !there {
        return Ok(false);
    }
    let to = if next { "next" } else { "previous" };
    telly_kodi::call(kodi, "Player.GoTo", json!({"playerid": player, "to": to})).await?;
    Ok(true)
}

async fn web_chat(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> Response {
    let refuse = |status: StatusCode, why: &str| (status, Json(json!({"reply": why}))).into_response();
    if let Err((status, why)) = from_page(&headers) {
        return refuse(status, why.trim());
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    if too_soon(&app.last_say) {
        return refuse(StatusCode::TOO_MANY_REQUESTS, "Too fast, try again");
    }
    // A tapped suggestion: no need to ask the model again.
    if let Some(query) = body["pick"].as_str().map(str::trim).filter(|q| !q.is_empty() && q.len() <= 400) {
        let (status, reply) = play_top(&app, query).await;
        return (status, Json(json!({"reply": reply.trim()}))).into_response();
    }
    let turns: Vec<chat::Turn> = serde_json::from_value(body["messages"].clone()).unwrap_or_default();
    if turns.is_empty() {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "Say something");
    }
    let config = &app.config;
    if config.relay_key.is_empty() {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "Chat needs relay_key in telly.toml. Search still works.");
    }
    let answer = match chat::ask(&config.relay_url, &config.relay_key, &config.relay_model, &turns, !config.composio_key.is_empty()).await {
        Ok(answer) => answer,
        Err(e) => {
            eprintln!("relay failed: {e}");
            return refuse(StatusCode::BAD_GATEWAY, "The assistant didn't answer. Try again.");
        }
    };
    let (mut lines, mut picks, mut videos) = (Vec::new(), Vec::new(), Vec::new());
    if !answer.text.is_empty() {
        lines.push(answer.text);
    }
    for action in answer.actions {
        match action {
            chat::Action::Play(query) => lines.push(play_top(&app, &query).await.1),
            chat::Action::Queue(query) => lines.push(match hits(&app, &query).await {
                Ok((ids, title)) => match enqueue(&app, &ids[0]).await {
                    Ok(()) => {
                        println!("queue {}", ids[0]);
                        format!("Queued: {title}")
                    }
                    Err(e) => kodi_down(e).1,
                },
                Err(failed) => failed.1,
            }),
            chat::Action::Search(query) => match youtube(&app, &query).await {
                Ok(found) => videos.extend(found),
                Err(failed) => lines.push(failed.1),
            },
            chat::Action::Mine(from, name, play) => {
                let (line, found) = mine_chat(&app, &from, name.as_deref(), play).await;
                lines.push(line);
                videos.extend(found);
            }
            chat::Action::Suggest(question, found) => {
                lines.push(question);
                picks.extend(found.into_iter().map(|p| json!({"label": p.label, "query": p.query})));
            }
            chat::Action::Control(order) => lines.push(command(&app, order).await.1),
        }
    }
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    Json(json!({"reply": lines.join("\n"), "picks": picks, "videos": videos, "calls": answer.calls})).into_response()
}

/// Questions for the trivia game, or puzzles for `{"kind": "emoji"}`: whatever is ready, at once. New ones are written
/// in the background.
async fn web_trivia(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> Response {
    if let Err(refused) = from_page(&headers) {
        return refused.into_response();
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let emoji = body["kind"] == "emoji";
    let shelf = if emoji { &app.emoji } else { &app.trivia };
    let (questions, low) = {
        let mut store = shelf.store.lock().unwrap();
        let questions = store.take(10);
        if !questions.is_empty() {
            store.save(&shelf.file);
        }
        (questions, store.is_low())
    };
    if low && !app.config.relay_key.is_empty() && !shelf.writing.swap(true, Relaxed) {
        tokio::spawn(refill_trivia(app.clone(), emoji));
    }
    Json(questions).into_response()
}

async fn refill_trivia(app: Arc<App>, emoji: bool) {
    let config = &app.config;
    let shelf = if emoji { &app.emoji } else { &app.trivia };
    // Bounded, in case the relay only repeats itself.
    for _ in 0..12 {
        if !shelf.store.lock().unwrap().is_low() {
            break;
        }
        let topic = shelf.store.lock().unwrap().next_topic(emoji);
        match trivia::write(&config.relay_url, &config.relay_key, &config.relay_model, topic, emoji).await {
            Ok(questions) => {
                let mut store = shelf.store.lock().unwrap();
                println!("trivia: {} questions about {topic}", questions.len());
                store.add(questions);
                store.save(&shelf.file);
            }
            // The next game asks again.
            Err(e) => {
                eprintln!("trivia failed: {e}");
                break;
            }
        }
        // Easy on a free relay.
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
    shelf.writing.store(false, Relaxed);
}

/// The arrow pad and its neighbours, as Kodi's own input actions.
const KEYS: [(&str, &str); 8] = [
    ("up", "Input.Up"),
    ("down", "Input.Down"),
    ("left", "Input.Left"),
    ("right", "Input.Right"),
    ("ok", "Input.Select"),
    ("back", "Input.Back"),
    ("home", "Input.Home"),
    ("menu", "Input.ContextMenu"),
];

/// The page's remote buttons: the same orders the chat can give, plus Kodi's keys, without the relay.
async fn web_control(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> (StatusCode, String) {
    if let Err(refused) = from_page(&headers) {
        return refused;
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    // The page's mute button shows which way it is, so both answers come from Kodi.
    let toggle = body["action"] == "toggle_mute";
    if toggle || body["action"] == "mute_state" {
        let kodi = &app.config.kodi;
        let muted = if toggle {
            telly_kodi::call(kodi, "Application.SetMute", json!({"mute": "toggle"})).await
        } else {
            telly_kodi::call(kodi, "Application.GetProperties", json!({"properties": ["muted"]})).await.map(|p| p["muted"].clone())
        };
        return match muted {
            Ok(muted) => (StatusCode::OK, if muted == true { "Muted\n" } else { "Sound on\n" }.into()),
            Err(e) => kodi_down(e),
        };
    }
    if let Some((_, method)) = KEYS.iter().find(|(name, _)| body["action"] == *name) {
        // Says nothing on success: the TV shows what happened.
        return match telly_kodi::call(&app.config.kodi, method, json!({})).await {
            Ok(_) => (StatusCode::OK, String::new()),
            Err(e) => kodi_down(e),
        };
    }
    match chat::CONTROLS.iter().find(|(name, _)| body["action"] == *name) {
        Some((_, order)) => command(&app, *order).await,
        None => (StatusCode::UNPROCESSABLE_ENTITY, "Unknown button\n".into()),
    }
}

const KEYBOARD_OPEN: &str = "Window.IsVisible(virtualkeyboard)";
const MAX_TYPED: usize = 500;

/// Fills in the keyboard that is open on the TV and confirms it. The text may be private, so it is never logged.
async fn web_type(State(app): State<Arc<App>>, headers: HeaderMap, body: String) -> (StatusCode, String) {
    if let Err(refused) = from_page(&headers) {
        return refused;
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let text = body["text"].as_str().unwrap_or_default();
    if text.is_empty() || text.chars().count() > MAX_TYPED {
        return (StatusCode::UNPROCESSABLE_ENTITY, format!("Type 1 to {MAX_TYPED} characters\n"));
    }
    let kodi = &app.config.kodi;
    // Kodi answers OK to SendText even when there is nothing to type into.
    match telly_kodi::call(kodi, "XBMC.GetInfoBooleans", json!({"booleans": [KEYBOARD_OPEN]})).await {
        Ok(state) if state[KEYBOARD_OPEN] == true => {}
        Ok(_) => return (StatusCode::CONFLICT, "Open a search or text box on the TV first\n".into()),
        Err(e) => return kodi_down(e),
    }
    match telly_kodi::call(kodi, "Input.SendText", json!({"text": text, "done": true})).await {
        Ok(_) => (StatusCode::OK, "Typed on the TV\n".into()),
        Err(e) => kodi_down(e),
    }
}

async fn command(app: &App, order: say::Order) -> (StatusCode, String) {
    match run(app, order).await {
        Ok(done) => {
            println!("command {order:?}");
            (StatusCode::OK, format!("{done}\n"))
        }
        Err(e) => kodi_down(e),
    }
}

async fn run(app: &App, order: say::Order) -> std::io::Result<&'static str> {
    use say::Order::*;
    let kodi = app.config.kodi.as_str();
    let call = |method, params| telly_kodi::call(kodi, method, params);
    match order {
        VolumeUp | VolumeDown => {
            let now = call("Application.GetProperties", json!({"properties": ["volume"]})).await?;
            let step = if order == VolumeUp { 10 } else { -10 };
            let volume = (now["volume"].as_i64().unwrap_or(50) + step).clamp(0, 100);
            call("Application.SetVolume", json!({"volume": volume})).await?;
            Ok(if order == VolumeUp { "Volume up" } else { "Volume down" })
        }
        Mute | Unmute => {
            call("Application.SetMute", json!({"mute": order == Mute})).await?;
            Ok(if order == Mute { "Muted" } else { "Sound on" })
        }
        Next | Previous => {
            if step_playlist(kodi, order).await? {
                return Ok(if order == Next { "Next video" } else { "Previous video" });
            }
            let found = {
                let mut queue = app.queue.lock().unwrap();
                let to = if order == Next { queue.1.checked_add(1) } else { queue.1.checked_sub(1) };
                to.and_then(|to| queue.0.get(to).cloned().inspect(|_| {
                    queue.1 = to;
                }))
            };
            let Some(id) = found else {
                return Ok("No other video to go to. Say what you want to watch");
            };
            telly_kodi::play_youtube(kodi, &[id]).await?;
            Ok(if order == Next { "Next video" } else { "Previous video" })
        }
        Pause | Resume | Stop => {
            let players = call("Player.GetActivePlayers", json!({})).await?;
            let Some(player) = players[0]["playerid"].as_i64() else {
                return Ok("Nothing is playing");
            };
            if order == Stop {
                call("Player.Stop", json!({"playerid": player})).await?;
                Ok("Stopped")
            } else {
                call("Player.PlayPause", json!({"playerid": player, "play": order == Resume})).await?;
                Ok(if order == Resume { "Playing again" } else { "Paused" })
            }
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
        fake_kodi_saying(json!("OK")).await
    }

    async fn fake_kodi_saying(result: serde_json::Value) -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0; 1024];
                let n = stream.read(&mut buf).await.unwrap();
                tx.send(String::from_utf8_lossy(&buf[..n]).into_owned()).unwrap();
                let answer = json!({"id": 1, "jsonrpc": "2.0", "result": result});
                let reply = format!(r#"{{"jsonrpc":"2.0","method":"Player.OnPlay"}}{answer}"#);
                stream.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        (addr, rx)
    }

    async fn daemon(kodi: String) -> SocketAddr {
        daemon_with_relay(kodi, "", "").await
    }

    /// Answers every request with `content` as the model's message.
    async fn fake_relay(content: &str) -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        fake_relay_message(json!({"content": content}), listener, url).await
    }

    async fn fake_relay_message(message: serde_json::Value, listener: TcpListener, url: String) -> (String, mpsc::UnboundedReceiver<String>) {
        let reply = json!({"choices": [{"message": message}]}).to_string();
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut seen = String::new();
                let mut buf = [0; 4096];
                // The body is one JSON object, so it ends with the closing brace.
                while !(seen.contains("max_tokens") && seen.ends_with('}')) {
                    let n = stream.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    seen.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
                tx.send(seen).unwrap();
                let head = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", reply.len());
                stream.write_all(format!("{head}{reply}").as_bytes()).await.unwrap();
            }
        });
        (url, rx)
    }

    const SAY: &str = "POST /web/say HTTP/1.1\r\nHost: t\r\nContent-Type: application/json";

    #[tokio::test]
    async fn spoken_command_reaches_kodi_and_relay_gets_only_the_sentence() {
        let (kodi, mut calls) = fake_kodi().await;
        let (relay, mut asked) = fake_relay(r#"{"command":"mute"}"#).await;
        let addr = daemon_with_relay(kodi, &relay, "relay-test-key").await;
        let reply = request(addr, SAY, r#"{"text":"diam dulu dong"}"#).await;
        assert!(reply.starts_with("HTTP/1.1 200") && reply.contains("Muted"), "{reply}");
        assert!(calls.recv().await.unwrap().contains("Application.SetMute"));
        let asked = asked.recv().await.unwrap();
        assert!(asked.contains("diam dulu dong") && asked.contains("Bearer relay-test-key"), "{asked}");
        assert!(!asked.contains(TOKEN));
    }

    #[tokio::test]
    async fn without_a_relay_key_the_words_are_searched() {
        let (relay, mut asked) = fake_relay(r#"{"command":"mute"}"#).await;
        let addr = daemon_with_relay("127.0.0.1:1".into(), &relay, "").await;
        // Reaches the YouTube search, which has no key in this test.
        let reply = request(addr, SAY, r#"{"text":"pause"}"#).await;
        assert!(reply.starts_with("HTTP/1.1 503"), "{reply}");
        assert!(asked.try_recv().is_err());
    }

    async fn daemon_with_relay(kodi: String, relay: &str, relay_key: &str) -> SocketAddr {
        daemon_from(config(kodi, relay, relay_key)).await
    }

    fn config(kodi: String, relay: &str, relay_key: &str) -> Config {
        Config { token: TOKEN.into(), bind: default_bind(), kodi, youtube_settings: "/nonexistent".into(), relay_url: relay.into(), relay_key: relay_key.into(), relay_model: "m".into(), composio_key: String::new(), composio_url: String::new(), trivia_file: "/nonexistent/trivia".into() }
    }

    async fn daemon_from(config: Config) -> SocketAddr {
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
        assert!(calls.recv().await.unwrap().contains("Playlist.Clear"));
        let call = calls.recv().await.unwrap();
        assert!(call.contains("plugin://plugin.video.youtube/play/?video_id=dQw4w9WgXcQ"), "{call}");
        assert!(calls.recv().await.unwrap().contains("Player.Open"));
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
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("TV remote"), "{page}");
        let icon = request(addr, "GET /icon.svg HTTP/1.1\r\nHost: t", "").await;
        assert!(icon.contains("content-type: image/svg+xml") && icon.contains("<svg"), "{icon}");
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
        assert!(calls.recv().await.unwrap().contains("Playlist.Clear"));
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

    async fn relay_calling(name: &str, arguments: &str) -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let call = json!({"function": {"name": name, "arguments": arguments}});
        fake_relay_message(json!({"content": null, "tool_calls": [call]}), listener, url).await
    }

    const CHAT: &str = "POST /web/chat HTTP/1.1\r\nHost: t\r\nContent-Type: application/json";

    #[tokio::test]
    async fn chat_runs_the_tool_the_model_calls() {
        let (kodi, mut calls) = fake_kodi().await;
        let (relay, mut asked) = relay_calling("mute", "{}").await;
        let addr = daemon_with_relay(kodi, &relay, "relay-test-key").await;
        // Longer than the limit of the other routes.
        let old = json!({"role": "user", "text": "lama ".repeat(1200)});
        let body = json!({"messages": [old, {"role": "user", "text": "diam dong"}]}).to_string();
        let reply = request(addr, CHAT, &body).await;
        assert!(reply.starts_with("HTTP/1.1 200") && reply.contains("Muted") && reply.contains("\"mute\""), "{reply}");
        assert!(calls.recv().await.unwrap().contains("Application.SetMute"));
        let asked = asked.recv().await.unwrap();
        assert!(asked.contains("diam dong") && asked.contains("\"tools\""), "{asked}");
        assert!(!asked.contains(TOKEN));
    }

    #[tokio::test]
    async fn chat_suggestions_reach_the_page_and_leave_the_tv_alone() {
        let (kodi, mut calls) = fake_kodi().await;
        let (relay, _asked) = relay_calling("suggest", r#"{"question":"Jazz atau lofi?","picks":[{"label":"Jazz","query":"jazz"}]}"#).await;
        let addr = daemon_with_relay(kodi, &relay, "relay-test-key").await;
        let reply = request(addr, CHAT, r#"{"messages":[{"role":"user","text":"bosen"}]}"#).await;
        assert!(reply.contains("Jazz atau lofi?") && reply.contains(r#""label":"Jazz""#), "{reply}");
        assert!(calls.try_recv().is_err());
    }

    #[test]
    fn picks_go_ahead_of_autoplay() {
        let coming = |ids: &[&str]| json!(ids.iter().map(|id| json!({"file": telly_kodi::youtube_path(id)})).collect::<Vec<_>>());
        let picked = ["a".to_string(), "b".to_string()];
        assert_eq!(picked_ahead(&coming(&["auto"]), &picked), 0);
        assert_eq!(picked_ahead(&coming(&["a", "b", "auto", "auto2"]), &picked), 2);
        assert_eq!(picked_ahead(&coming(&[]), &picked), 0);
        assert_eq!(picked_ahead(&json!(null), &picked), 0);
    }

    #[tokio::test]
    async fn queueing_on_an_idle_tv_starts_the_playlist() {
        let (kodi, mut calls) = fake_kodi().await;
        enqueue(&App::new(config(kodi, "", "")), "dQw4w9WgXcQ").await.unwrap();
        for method in ["Player.GetActivePlayers", "Playlist.Clear", "Playlist.Add", "Player.Open"] {
            assert!(calls.recv().await.unwrap().contains(method), "{method}");
        }
    }

    #[tokio::test]
    async fn remote_buttons_are_guarded_and_limited() {
        let (kodi, mut calls) = fake_kodi().await;
        let addr = daemon(kodi).await;
        let head = |kind: &str| format!("POST /web/control HTTP/1.1\r\nHost: t\r\nContent-Type: {kind}");
        let cross = request(addr, &head("text/plain"), r#"{"action":"mute"}"#).await;
        assert!(cross.starts_with("HTTP/1.1 415"), "{cross}");
        let unknown = request(addr, &head("application/json"), r#"{"action":"System.Shutdown"}"#).await;
        assert!(unknown.starts_with("HTTP/1.1 422"), "{unknown}");
        assert!(calls.try_recv().is_err());
        for _ in 0..2 {
            // No rate limit: volume gets tapped repeatedly.
            let ok = request(addr, &head("application/json"), r#"{"action":"mute"}"#).await;
            assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        }
        assert!(calls.recv().await.unwrap().contains("Application.SetMute"));
        calls.recv().await.unwrap();
        for (action, method) in KEYS {
            let ok = request(addr, &head("application/json"), &json!({"action": action}).to_string()).await;
            assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
            assert!(calls.recv().await.unwrap().contains(method));
        }
        for (action, sent) in [("toggle_mute", r#""mute":"toggle""#), ("mute_state", "Application.GetProperties")] {
            let ok = request(addr, &head("application/json"), &json!({"action": action}).to_string()).await;
            assert!(ok.contains("Sound on"), "{ok}");
            assert!(calls.recv().await.unwrap().contains(sent));
        }
    }

    #[tokio::test]
    async fn typing_goes_only_into_an_open_keyboard() {
        let head = |kind: &str| format!("POST /web/type HTTP/1.1\r\nHost: t\r\nContent-Type: {kind}");
        let body = r#"{"text":"The \"Boys\" é"}"#;

        let (kodi, mut calls) = fake_kodi_saying(json!({KEYBOARD_OPEN: true})).await;
        let addr = daemon(kodi).await;
        let cross = request(addr, &head("text/plain"), body).await;
        assert!(cross.starts_with("HTTP/1.1 415"), "{cross}");
        for bad in [r#"{"text":""}"#.into(), r#"{"text":5}"#.into(), json!({"text": "x".repeat(MAX_TYPED + 1)}).to_string()] {
            let refused = request(addr, &head("application/json"), &bad).await;
            assert!(refused.starts_with("HTTP/1.1 422"), "{refused}");
        }
        assert!(calls.try_recv().is_err());
        let ok = request(addr, &head("application/json"), body).await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(calls.recv().await.unwrap().contains(KEYBOARD_OPEN));
        let sent: serde_json::Value = serde_json::from_str(&calls.recv().await.unwrap()).unwrap();
        assert_eq!(sent["method"], "Input.SendText");
        assert_eq!(sent["params"], json!({"text": "The \"Boys\" é", "done": true}));

        let (kodi, mut calls) = fake_kodi_saying(json!({KEYBOARD_OPEN: false})).await;
        let closed = request(daemon(kodi).await, &head("application/json"), body).await;
        assert!(closed.starts_with("HTTP/1.1 409"), "{closed}");
        calls.recv().await.unwrap();
        assert!(calls.try_recv().is_err());
    }

    /// Composio's MCP endpoint: a session on initialize, then an event stream per tool call.
    async fn fake_composio() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut seen = String::new();
                let mut buf = [0; 4096];
                while !seen.ends_with('}') {
                    let n = stream.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    seen.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
                assert!(seen.contains("x-consumer-api-key: ck-test"), "{seen}");
                let items = if seen.contains("LIST_USER_PLAYLISTS") {
                    json!([{"id": "PL1", "snippet": {"title": "Jazz Malam"}}])
                } else {
                    let video = |id: &str| json!({"snippet": {"title": "Secret title", "videoOwnerChannelTitle": "C", "resourceId": {"videoId": id}}});
                    json!([video("dQw4w9WgXcQ"), video("eRsGyueVLvQ")])
                };
                let body = if seen.contains("tools/call") {
                    assert!(seen.contains("Mcp-Session-Id: s1"), "{seen}");
                    let text = json!({"data": {"results": [{"response": {"data": {"items": items}}}]}}).to_string();
                    format!("event: message\ndata: {}\n\n", json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": text}]}}))
                } else {
                    String::new()
                };
                let head = format!("HTTP/1.1 200 OK\r\nMcp-Session-Id: s1\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(format!("{head}{body}").as_bytes()).await.unwrap();
            }
        });
        url
    }

    #[tokio::test]
    async fn own_lists_are_hidden_without_a_key() {
        let addr = daemon("127.0.0.1:1".into()).await;
        let features = request(addr, "GET /web/features HTTP/1.1\r\nHost: t", "").await;
        assert!(features.ends_with(r#"{"mine":false}"#), "{features}");
        let reply = request(addr, "POST /web/mine HTTP/1.1\r\nHost: t\r\nContent-Type: application/json", r#"{"from":"liked"}"#).await;
        assert!(reply.starts_with("HTTP/1.1 503"), "{reply}");
    }

    #[tokio::test]
    async fn chat_plays_my_playlist_without_telling_the_relay() {
        let (kodi, mut calls) = fake_kodi().await;
        let (relay, mut asked) = relay_calling("my_library", r#"{"from":"playlists","name":"jazz","play":true}"#).await;
        let addr = daemon_from(Config { composio_key: "ck-test".into(), composio_url: fake_composio().await, ..config(kodi, &relay, "k") }).await;
        let reply = request(addr, CHAT, r#"{"messages":[{"role":"user","text":"puterin playlist jazz aku"}]}"#).await;
        assert!(reply.contains("Playing 2 videos") && !reply.contains("ck-test"), "{reply}");
        let mut sent = String::new();
        while let Ok(call) = calls.try_recv() {
            sent += &call;
        }
        assert!(sent.contains("Playlist.Add") && sent.contains("dQw4w9WgXcQ") && sent.contains("eRsGyueVLvQ"), "{sent}");
        let asked = asked.recv().await.unwrap();
        assert!(asked.contains("my_library") && !asked.contains("Jazz Malam") && !asked.contains("ck-test"), "{asked}");
    }

    #[tokio::test]
    async fn trivia_is_written_ahead_and_served_once() {
        let (relay, mut asked) = fake_relay(&json!([trivia::tests::sample("Which planet is red?")]).to_string()).await;
        let file = std::env::temp_dir().join(format!("telly-trivia-{}.json", std::process::id()));
        let file = file.to_str().unwrap().to_string();
        let addr = daemon_from(Config { trivia_file: file.clone(), ..config("127.0.0.1:1".into(), &relay, "k") }).await;
        let get = || request(addr, "POST /web/trivia HTTP/1.1\r\nHost: t\r\nContent-Type: application/json", "{}");
        let first = get().await;
        assert!(first.starts_with("HTTP/1.1 200") && first.ends_with("[]"), "{first}");
        assert!(!asked.recv().await.unwrap().contains(TOKEN));
        for _ in 0..50 {
            if std::path::Path::new(&file).exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(get().await.contains("Which planet is red?"));
        assert!(get().await.ends_with("[]"));
        std::fs::remove_file(file).unwrap();
        let cross = request(addr, "POST /web/trivia HTTP/1.1\r\nHost: t\r\nContent-Type: text/plain", "").await;
        assert!(cross.starts_with("HTTP/1.1 415"), "{cross}");
    }

    #[test]
    fn only_local_peers() {
        for (ip, local) in [("192.168.1.20", true), ("10.0.0.1", true), ("127.0.0.1", true), ("8.8.8.8", false), ("100.64.0.1", false)] {
            assert_eq!(is_local(ip.parse().unwrap()), local, "{ip}");
        }
    }
}
