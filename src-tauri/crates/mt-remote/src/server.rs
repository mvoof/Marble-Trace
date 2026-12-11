//! HTTP + WebSocket server that serves the overlay bundle to devices on the
//! LAN.
//!
//! The page a browser gets is the same frontend build the overlay windows run;
//! only the transport differs. Assets come from the bundle the app embeds
//! (`BundleAssets`) in a packaged build and are proxied to the Vite dev server
//! in development, so
//! `npm run tauri:dev` serves a remote screen without a separate build step.
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;
use tracing::{info, warn};

use super::csp;
use super::hub::RemoteHub;
use super::pages::{index_page, unauthorized_page};
use mt_model::app::remote::RemoteDevice;
use mt_model::contract::client_protocol::ClientEnvelope;
use mt_model::contract::event_sink::EventSink;
use mt_model::utils::lock_or_recover;

/// The page every remote screen loads. A separate entry from the app windows': it
/// pulls no Tauri API, so it also runs in a plain browser.
const REMOTE_ENTRY: &str = "remote.html";

pub use mt_model::contract::events::EVENT_REMOTE_DEVICE;

/// Policy violation — the close code the remote page reads as "wrong token".
const CLOSE_UNAUTHORIZED: u16 = 1008;

/// Where the Vite dev server lives while `tauri:dev` runs.
const DEV_ORIGIN: &str = "http://localhost:1420";

/// One file of the frontend bundle.
pub struct BundleAsset {
    pub bytes: Vec<u8>,
    pub mime_type: String,
}

/// The frontend bundle the app embeds, keyed by path relative to its root
/// (`assets/...`, `fonts/...`, `remote.html`).
pub trait BundleAssets: Send + Sync {
    fn get(&self, path: String) -> Option<BundleAsset>;
}

/// What the app hands the server: where device reports go, and the bundle.
///
/// Both behind an `Arc` because axum clones the state on every request, on
/// any worker thread. The app's implementations hold an `AppHandle`, whose
/// clone bumps a non-atomic `Rc` inside tao's Windows event loop: a page
/// reload's burst of parallel requests raced that count until the process
/// aborted with ILLEGAL_INSTRUCTION. Cloning the `Arc` never clones the handle.
#[derive(Clone)]
pub struct RemoteHost {
    pub sink: Arc<dyn EventSink>,
    pub assets: Arc<dyn BundleAssets>,
    pub wheel_dir: PathBuf,
}

#[derive(Clone)]
struct ServerState {
    host: RemoteHost,
    hub: Arc<RemoteHub>,
    dev: bool,
}

/// The only thing a client may send: what its own display looks like. It is
/// recorded and shown in settings, and never applied to anything on its own —
/// remote screens stay read-only.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ClientMessage {
    PageNext,
    PagePrevious,
    // `rename_all` above renames the variants, not their fields — the payload
    // is camelCase on the wire, so the fields need their own rule.
    #[serde(rename_all = "camelCase")]
    Hello {
        #[serde(default)]
        viewport_width: u32,
        #[serde(default)]
        viewport_height: u32,
        #[serde(default)]
        screen_width: u32,
        #[serde(default)]
        screen_height: u32,
        #[serde(default)]
        pixel_ratio: f32,
        #[serde(default)]
        standalone: bool,
    },
}

#[derive(Deserialize)]
struct AuthQuery {
    #[serde(default, alias = "t")]
    token: Option<String>,
    #[serde(default)]
    screen: Option<String>,
}

/// Best-effort LAN address, for the URL shown in settings. Loopback means the
/// machine has no usable network interface, and the URL is only good on the
/// host itself.
pub fn local_ip() -> String {
    local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| Ipv4Addr::LOCALHOST.to_string())
}

/// Takes the port the server will run on.
///
/// Separate from `serve` so a clash surfaces to the caller as a value rather
/// than inside a spawned task: the command retries it, and hands what is left
/// of the failure to the settings UI. `lan` decides the bind address — with it
/// off the server is reachable from the host only, which is the safe default
/// for a machine on an untrusted network.
pub async fn bind(port: u16, lan: bool) -> Result<TcpListener, String> {
    let host = if lan {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };

    let addr = SocketAddr::from((host, port));

    TcpListener::bind(addr)
        .await
        .map_err(|error| format!("failed to bind {addr}: {error}"))
}

/// Runs the server on an already bound listener until `shutdown` resolves.
///
/// `generation` is the caller's claim on the hub: the flags are cleared on the
/// way out only while this is still the server that owns them.
pub async fn serve(
    host: RemoteHost,
    hub: Arc<RemoteHub>,
    listener: TcpListener,
    lan: bool,
    generation: u64,
    shutdown: tokio::sync::oneshot::Receiver<()>,
) -> Result<(), String> {
    let addr = listener
        .local_addr()
        .map(|value| value.to_string())
        .unwrap_or_else(|_| String::from("?"));

    let dev = cfg!(debug_assertions);

    let state = ServerState {
        host,
        hub: Arc::clone(&hub),
        dev,
    };

    let router = Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .route("/ws", get(websocket))
        .route("/r/{slug}", get(remote_page))
        .route("/r/{slug}/", get(remote_page))
        .route("/wheels/{name}", get(wheel_image))
        .fallback(get(asset))
        .layer(middleware::from_fn(csp::apply))
        .with_state(state);

    info!("remote: listening on {} (lan={})", addr, lan);

    let result = axum::serve(
        listener,
        // Connect info, so a request can be told apart by where it came from:
        // the machine running the app needs no token.
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = shutdown.await;
    })
    .await
    .map_err(|error| format!("remote server stopped: {error}"));

    if hub.generation.load(Ordering::Relaxed) == generation {
        hub.running.store(false, Ordering::Relaxed);
        hub.port.store(0, Ordering::Relaxed);
        hub.clear();
    }

    result
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

/// Serves a stored wheel image to authenticated remote screens.
async fn wheel_image(
    State(state): State<ServerState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(name): Path<String>,
    Query(query): Query<AuthQuery>,
) -> Response {
    if !authorized(&state, &peer, query.token.as_deref()) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    let Some(hash) = name.strip_suffix(".webp") else {
        return (StatusCode::NOT_FOUND, "wheel image not found").into_response();
    };

    if hash.len() != 64
        || !hash
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return (StatusCode::NOT_FOUND, "wheel image not found").into_response();
    }

    let path = state.host.wheel_dir.join(&name);

    match tokio::fs::read(path).await {
        Ok(bytes) => {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/webp"));
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=31536000, immutable"),
            );
            (StatusCode::OK, headers, bytes).into_response()
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (StatusCode::NOT_FOUND, "wheel image not found").into_response()
        }
        Err(error) => {
            warn!("remote: failed to read wheel image '{}': {}", name, error);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "failed to read wheel image",
            )
                .into_response()
        }
    }
}

/// Landing page listing the screens this server serves.
///
/// Behind the same token as everything else: without it the page says so and
/// lists nothing, so the screen names are not handed to whoever probes the port.
async fn index(
    State(state): State<ServerState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<AuthQuery>,
) -> Response {
    let language = language_of(&state.hub);

    if !authorized(&state, &peer, query.token.as_deref()) {
        return unauthorized_page(&language, "/");
    }

    index_page(
        &state.hub.screens(),
        &query.token.unwrap_or_default(),
        &language,
    )
}

/// Serves the remote entry for `/r/<slug>`. The slug itself is read by the
/// page from its own URL — the server does not need to template anything in.
async fn remote_page(
    State(state): State<ServerState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(slug): Path<String>,
    Query(query): Query<AuthQuery>,
) -> Response {
    if !authorized(&state, &peer, query.token.as_deref()) {
        return unauthorized_page(&language_of(&state.hub), &format!("/r/{slug}"));
    }

    if slug.is_empty() {
        return (StatusCode::NOT_FOUND, "unknown screen").into_response();
    }

    serve_asset(&state, REMOTE_ENTRY).await
}

/// Everything that is not a route is a bundle asset.
async fn asset(State(state): State<ServerState>, uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');

    if path.is_empty() || path == "r" || path == "r/" {
        return (StatusCode::NOT_FOUND, "no screen selected").into_response();
    }

    // The query travels with the path: in development Vite serves a JSON file
    // as a raw document, and the very same file as an ES module only when asked
    // with `?import`. Dropping it hands the browser JSON where it expects a
    // module.
    serve_asset_with_query(&state, path, uri.query()).await
}

async fn serve_asset(state: &ServerState, path: &str) -> Response {
    serve_asset_with_query(state, path, None).await
}

/// A page under `/r/<slug>` asks for its assets relative to that path, so the
/// screen prefix (`/r/<slug>/...` or `/r/...`) is stripped to match the bundle
/// root — Vite's in development, the embedded one in a build.
fn strip_screen_path(path: &str) -> &str {
    let path = path.trim_start_matches('/');
    let Some(rest) = path.strip_prefix("r/") else {
        return path;
    };

    if let Some((first, tail)) = rest.split_once('/') {
        if is_asset_root(first) {
            rest
        } else {
            tail
        }
    } else {
        rest
    }
}

fn is_asset_root(segment: &str) -> bool {
    matches!(
        segment,
        "assets" | "fonts" | "public" | "src" | "node_modules"
    ) || segment.starts_with('@')
}

async fn serve_asset_with_query(state: &ServerState, path: &str, query: Option<&str>) -> Response {
    if state.dev {
        return proxy_dev_asset(strip_screen_path(path), query).await;
    }

    // The embedded bundle is keyed by path relative to frontendDist (`assets/...`,
    // `fonts/...`, `remote.html`). The screen prefix has to come off before the
    // lookup, not after a miss: a prefixed path names no asset, and the
    // resolver's own fallback (`index.html`, which no entry is called any
    // more) would never find the file behind it.
    let asset = state.host.assets.get(strip_screen_path(path).to_string());

    let Some(asset) = asset else {
        return (StatusCode::NOT_FOUND, "asset not found").into_response();
    };

    let mut headers = HeaderMap::new();

    if let Ok(value) = asset.mime_type.parse() {
        headers.insert(header::CONTENT_TYPE, value);
    }

    (StatusCode::OK, headers, asset.bytes).into_response()
}

/// In development the bundle is not embedded, so the request is forwarded to
/// Vite. Only ever reached in a debug build.
async fn proxy_dev_asset(path: &str, query: Option<&str>) -> Response {
    let url = match query {
        Some(query) => format!("{DEV_ORIGIN}/{path}?{query}"),
        None => format!("{DEV_ORIGIN}/{path}"),
    };

    match reqwest::get(&url).await {
        Ok(upstream) => {
            let status =
                StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);

            let mime = upstream
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("application/octet-stream")
                .to_string();

            match upstream.bytes().await {
                Ok(body) => {
                    let mut headers = HeaderMap::new();

                    if let Ok(value) = mime.parse() {
                        headers.insert(header::CONTENT_TYPE, value);
                    }

                    (status, headers, body).into_response()
                }
                Err(error) => {
                    (StatusCode::BAD_GATEWAY, format!("dev proxy: {error}")).into_response()
                }
            }
        }
        Err(error) => (
            StatusCode::BAD_GATEWAY,
            format!("dev server unreachable at {DEV_ORIGIN}: {error}"),
        )
            .into_response(),
    }
}

async fn websocket(
    State(state): State<ServerState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<AuthQuery>,
    upgrade: WebSocketUpgrade,
) -> Response {
    // A browser cannot read the status of a failed upgrade — it only ever sees
    // close code 1006 and retries forever. Completing the handshake just to
    // close with 1008 is the one way to tell the page its token is wrong.
    if !authorized(&state, &peer, query.token.as_deref()) {
        return upgrade.on_upgrade(|mut socket| async move {
            let _ = socket
                .send(Message::Close(Some(CloseFrame {
                    code: CLOSE_UNAUTHORIZED,
                    reason: "invalid token".into(),
                })))
                .await;
        });
    }

    let screen = query.screen.unwrap_or_default();

    upgrade.on_upgrade(move |socket| client_loop(socket, state.host.sink, state.hub, screen))
}

/// One connected browser. Receives viewport reports and page steps scoped
/// to the screen selected during the WebSocket handshake.
async fn client_loop(
    socket: WebSocket,
    events: Arc<dyn EventSink>,
    hub: Arc<RemoteHub>,
    screen: String,
) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = hub.subscribe();

    if let Some(snapshot) = hub.snapshot_for(&screen) {
        if let Some(message) = RemoteHub::encode("snapshot", snapshot) {
            if sink
                .send(Message::Text(message.as_str().into()))
                .await
                .is_err()
            {
                return;
            }
        }
    }

    for message in hub.replay_messages() {
        if sink
            .send(Message::Text(message.as_str().into()))
            .await
            .is_err()
        {
            return;
        }
    }

    info!(
        "remote: client connected for screen '{}' ({} total)",
        screen,
        hub.client_count()
    );

    loop {
        tokio::select! {
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        record_client_message(events.as_ref(), &hub, &screen, text.as_str());
                    }
                    // Any other frame is ignored by design; only the close
                    // frame ends the loop.
                    Some(Ok(_)) => continue,
                    _ => break,
                }
            }
            broadcast = rx.recv() => {
                match broadcast {
                    Ok(message) => {
                        if sink.send(Message::Text(message.as_str().into())).await.is_err() {
                            break;
                        }
                    }
                    // The client could not keep up. Dropping it is right: it
                    // reconnects and starts from a fresh snapshot rather than
                    // painting a backlog of stale frames.
                    Err(RecvError::Lagged(skipped)) => {
                        warn!("remote: client lagged {} frames, dropping", skipped);

                        break;
                    }
                    Err(RecvError::Closed) => break,
                }
            }
        }
    }

    hub.mark_device_disconnected(&screen);

    if let Some(device) = hub.device_for(&screen) {
        emit_device(events.as_ref(), device);
    }

    info!("remote: client for screen '{}' disconnected", screen);
}

/// What one frame from a browser turns out to be.
#[derive(Debug, PartialEq)]
enum ClientFrame {
    /// A report of the device's own display.
    Device,
    Page(i8),
    /// A settings command of the client protocol (ADR-0007). Overlays send
    /// these to main; a remote screen never may, so it is refused here, before
    /// anything else could read it.
    Command,
    /// Anything else, malformed frames included.
    Ignored,
}

fn classify_client_frame(text: &str) -> ClientFrame {
    if matches!(
        serde_json::from_str::<ClientEnvelope>(text),
        Ok(ClientEnvelope::Command { .. })
    ) {
        return ClientFrame::Command;
    }

    match serde_json::from_str::<ClientMessage>(text) {
        Ok(ClientMessage::Hello { .. }) => ClientFrame::Device,
        Ok(ClientMessage::PageNext) => ClientFrame::Page(1),
        Ok(ClientMessage::PagePrevious) => ClientFrame::Page(-1),
        Err(_) => ClientFrame::Ignored,
    }
}

/// Handles viewport reports and page steps without accepting settings commands.
fn record_client_message(sink: &dyn EventSink, hub: &RemoteHub, screen: &str, text: &str) {
    match classify_client_frame(text) {
        ClientFrame::Device => {}
        ClientFrame::Page(direction) => {
            if hub.snapshot_for(screen).is_some() {
                let payload = serde_json::json!({ "slug": screen, "direction": direction });
                if let Err(error) = sink.emit("remote://page-step", &payload) {
                    warn!("remote: failed to emit page step: {}", error);
                }
            }
            return;
        }
        ClientFrame::Command => {
            warn!(
                "remote: refused a settings command from screen '{}'",
                screen
            );

            return;
        }
        ClientFrame::Ignored => return,
    }

    let Ok(ClientMessage::Hello {
        viewport_width,
        viewport_height,
        screen_width,
        screen_height,
        pixel_ratio,
        standalone,
    }) = serde_json::from_str::<ClientMessage>(text)
    else {
        return;
    };

    let device = RemoteDevice {
        slug: screen.to_string(),
        viewport_width,
        viewport_height,
        screen_width,
        screen_height,
        pixel_ratio,
        standalone,
        connected: true,
    };

    hub.set_device(device.clone());
    emit_device(sink, device);
}

/// Tells the main window a device reported itself, so the settings UI reflects
/// it without polling and a brand-new screen can be fitted to it once.
fn emit_device(sink: &dyn EventSink, device: RemoteDevice) {
    if let Err(error) = sink.emit(EVENT_REMOTE_DEVICE, &device) {
        warn!("remote: failed to emit device event: {}", error);
    }
}

/// The URL a user types on the tablet, shown in settings next to the QR code.
pub fn screen_url(ip: &str, port: u16, slug: &str, token: &str) -> String {
    if token.is_empty() {
        format!("http://{ip}:{port}/r/{slug}")
    } else {
        format!("http://{ip}:{port}/r/{slug}?t={token}")
    }
}

/// Reads the token without exposing the mutex to callers.
pub fn token_of(hub: &RemoteHub) -> String {
    lock_or_recover(&hub.token).clone()
}

/// Whether a request may proceed.
///
/// A request from this very machine never needs a token: the app is running
/// here, the token is printed here, and the settings file is right there on
/// disk — asking for it protects nothing and only makes `localhost:8787`
/// useless. It also lets an OBS browser source use a plain address. TCP will
/// not let a machine elsewhere claim a loopback peer address, so this cannot be
/// reached from the network.
fn authorized(state: &ServerState, peer: &SocketAddr, token: Option<&str>) -> bool {
    peer.ip().is_loopback() || state.hub.accepts(token)
}

fn language_of(hub: &RemoteHub) -> String {
    lock_or_recover(&hub.language).clone()
}

#[cfg(test)]
mod tests {
    use super::{classify_client_frame, strip_screen_path, ClientFrame};

    #[test]
    fn accepts_the_two_page_steps() {
        assert_eq!(
            classify_client_frame(r#"{"type":"pageNext"}"#),
            ClientFrame::Page(1)
        );
        assert_eq!(
            classify_client_frame(r#"{"type":"pagePrevious"}"#),
            ClientFrame::Page(-1)
        );
    }

    #[test]
    fn refuses_a_settings_command_from_a_browser() {
        let command = r#"{"kind":"command","clientId":"overlay-1","commandNo":1,"layoutId":"layout","command":{"kind":"setEnabled","widgetId":"fuel","enabled":false}}"#;

        assert_eq!(classify_client_frame(command), ClientFrame::Command);
    }

    #[test]
    fn still_takes_the_device_report() {
        let report = r#"{"type":"hello","viewportWidth":1280,"viewportHeight":800}"#;

        assert_eq!(classify_client_frame(report), ClientFrame::Device);
    }

    #[test]
    fn ignores_anything_else() {
        assert_eq!(classify_client_frame("not json"), ClientFrame::Ignored);
        assert_eq!(
            classify_client_frame(r#"{"kind":"hello","clientId":"overlay-1"}"#),
            ClientFrame::Ignored
        );
    }

    #[test]
    fn leaves_direct_assets_untouched() {
        assert_eq!(strip_screen_path("assets/remote.js"), "assets/remote.js");
        assert_eq!(strip_screen_path("/assets/remote.js"), "assets/remote.js");
        assert_eq!(strip_screen_path("src/remote.tsx"), "src/remote.tsx");
        assert_eq!(strip_screen_path("/@vite/client"), "@vite/client");
    }

    #[test]
    fn strips_leading_r_prefix_when_followed_by_asset_root() {
        assert_eq!(strip_screen_path("r/assets/remote.js"), "assets/remote.js");
        assert_eq!(strip_screen_path("/r/assets/remote.js"), "assets/remote.js");
        assert_eq!(
            strip_screen_path("r/fonts/Rajdhani.woff2"),
            "fonts/Rajdhani.woff2"
        );
        assert_eq!(strip_screen_path("r/src/remote.tsx"), "src/remote.tsx");
        assert_eq!(strip_screen_path("r/@vite/client"), "@vite/client");
    }

    #[test]
    fn strips_both_r_and_slug_when_slug_is_present() {
        assert_eq!(
            strip_screen_path("r/main-screen/assets/remote.js"),
            "assets/remote.js"
        );
        assert_eq!(
            strip_screen_path("/r/main-screen/assets/remote.js"),
            "assets/remote.js"
        );
        assert_eq!(
            strip_screen_path("r/tablet/fonts/Rajdhani.woff2"),
            "fonts/Rajdhani.woff2"
        );
        assert_eq!(
            strip_screen_path("r/obs-overlay/src/remote.tsx"),
            "src/remote.tsx"
        );
    }
}
