use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use discord_rich_presence::activity::{Activity, ActivityType, Assets, Button, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::accept_async;
use tungstenite::Message;

pub const DEFAULT_PORT: u16 = 6464;
pub const DEFAULT_CLIENT_ID: &str = "1338882806171959327";
const PAUSE_STATE_LABEL: &str = "⏸️ En pause";

type RpcResult<T> = Result<T, String>;

fn rpc_err(err: Box<dyn std::error::Error>) -> String {
    err.to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordLinkState {
    Connected,
    Disconnected,
}

#[derive(Debug, Deserialize)]
struct BridgeMessage {
    #[allow(dead_code)]
    v: u8,
    #[serde(rename = "type")]
    kind: String,
    payload: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct PresencePayload {
    details: Option<String>,
    state: Option<String>,
    #[serde(rename = "largeImageUrl")]
    large_image_url: Option<String>,
    #[serde(rename = "largeText")]
    large_text: Option<String>,
    #[serde(rename = "smallImageKey")]
    small_image_key: Option<String>,
    #[serde(rename = "smallImageText")]
    small_image_text: Option<String>,
    buttons: Option<Vec<ButtonPayload>>,
    #[serde(rename = "activityType")]
    activity_type: Option<u8>,
    #[serde(rename = "positionSec")]
    position_sec: Option<i64>,
    #[serde(rename = "durationSec")]
    duration_sec: Option<i64>,
    #[serde(rename = "isPaused")]
    is_paused: Option<bool>,
}

#[derive(Debug, Deserialize, Clone)]
struct ButtonPayload {
    label: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct UpdatePayload {
    #[serde(rename = "positionSec")]
    position_sec: i64,
    #[serde(rename = "durationSec")]
    duration_sec: i64,
    #[serde(rename = "isPaused")]
    is_paused: bool,
}

pub struct RpcState {
    client_id: String,
    client: Option<DiscordIpcClient>,
    last_details: Option<String>,
    last_state: Option<String>,
    last_large_image: Option<String>,
    last_large_text: Option<String>,
    last_small_image: Option<String>,
    last_small_text: Option<String>,
    last_buttons: Vec<ButtonPayload>,
    last_activity_type: u8,
    last_position_sec: i64,
    last_duration_sec: i64,
    last_paused: bool,
    last_state_playing: Option<String>,
    frozen_position_sec: Option<i64>,
}

impl RpcState {
    pub fn new(client_id: impl Into<String>) -> Self {
        let client_id = client_id.into();
        let mut state = Self {
            client_id: client_id.clone(),
            client: None,
            last_details: None,
            last_state: None,
            last_large_image: None,
            last_large_text: None,
            last_small_image: None,
            last_small_text: None,
            last_buttons: Vec::new(),
            last_activity_type: 3,
            last_position_sec: 0,
            last_duration_sec: 0,
            last_paused: false,
            last_state_playing: None,
            frozen_position_sec: None,
        };
        let _ = state.try_connect();
        state
    }

    pub fn discord_state(&self) -> DiscordLinkState {
        if self.client.is_some() {
            DiscordLinkState::Connected
        } else {
            DiscordLinkState::Disconnected
        }
    }

    fn try_connect(&mut self) -> RpcResult<()> {
        let mut client = DiscordIpcClient::new(&self.client_id).map_err(rpc_err)?;
        client.connect().map_err(rpc_err)?;
        self.client = Some(client);
        Ok(())
    }

    fn ensure_connected(&mut self) -> RpcResult<()> {
        if self.client.is_some() {
            return Ok(());
        }
        self.try_connect()
    }

    fn clear(&mut self) -> RpcResult<()> {
        self.last_details = None;
        self.last_state = None;
        self.last_large_image = None;
        self.last_large_text = None;
        self.last_small_image = None;
        self.last_small_text = None;
        self.last_buttons.clear();
        self.last_position_sec = 0;
        self.last_duration_sec = 0;
        self.last_paused = false;
        self.last_state_playing = None;
        self.frozen_position_sec = None;

        if let Some(client) = self.client.as_mut() {
            if client.clear_activity().is_err() {
                self.client = None;
            }
        }
        Ok(())
    }

    fn set_presence(&mut self, payload: PresencePayload) -> RpcResult<()> {
        self.last_details = payload.details.clone();
        let paused = payload.is_paused.unwrap_or(false);
        if let Some(state) = payload.state.as_deref() {
            if paused && state == PAUSE_STATE_LABEL {
                // Garder l'état « lecture » si on reçoit une présence déjà en pause.
            } else {
                self.last_state_playing = Some(state.to_string());
            }
        }
        self.last_state = payload.state.clone();
        self.last_large_image = payload.large_image_url.clone();
        self.last_large_text = payload.large_text.clone();
        self.last_small_image = payload.small_image_key.clone();
        self.last_small_text = payload.small_image_text.clone();
        self.last_activity_type = payload.activity_type.unwrap_or(3);
        self.last_buttons = payload.buttons.unwrap_or_default();

        let position = payload.position_sec.unwrap_or(0).max(0);
        let duration = payload.duration_sec.unwrap_or(0).max(0);
        // Présence complète : réinitialiser le gel (seek, changement play/pause, etc.)
        self.frozen_position_sec = None;
        self.last_paused = false;
        self.apply_timestamps(position, duration, paused)?;
        self.push_activity()
    }

    fn update(&mut self, payload: UpdatePayload) -> RpcResult<()> {
        self.apply_timestamps(
            payload.position_sec.max(0),
            payload.duration_sec.max(0),
            payload.is_paused,
        )?;
        self.push_activity()
    }

    fn apply_timestamps(&mut self, position: i64, duration: i64, paused: bool) -> RpcResult<()> {
        self.last_duration_sec = duration;

        if paused {
            if !self.last_paused {
                self.frozen_position_sec = Some(position);
            }
            self.last_position_sec = self.frozen_position_sec.unwrap_or(position);
        } else {
            self.frozen_position_sec = None;
            self.last_position_sec = position;
        }

        self.last_paused = paused;
        Ok(())
    }

    fn display_state(&self) -> &str {
        if self.last_paused {
            return PAUSE_STATE_LABEL;
        }
        self.last_state_playing
            .as_deref()
            .or(self.last_state.as_deref())
            .unwrap_or("")
    }

    fn push_activity(&mut self) -> RpcResult<()> {
        self.ensure_connected()?;

        let details = self.last_details.as_deref().unwrap_or("");
        let state = self.display_state().to_string();
        let mut activity = Activity::new()
            .details(details)
            .state(&state)
            .activity_type(map_activity_type(self.last_activity_type));

        if let Some(text) = self.last_large_text.as_deref() {
            let large_image = self.last_large_image.as_deref().unwrap_or("");
            let small_image = self.last_small_image.as_deref().unwrap_or("");
            let small_text = self.last_small_text.as_deref().unwrap_or("");
            let mut assets = Assets::new();
            if !large_image.is_empty() {
                assets = assets.large_image(large_image);
            }
            if !text.is_empty() {
                assets = assets.large_text(text);
            }
            if !small_image.is_empty() {
                assets = assets.small_image(small_image);
            }
            if !small_text.is_empty() {
                assets = assets.small_text(small_text);
            }
            activity = activity.assets(assets);
        } else if let Some(url) = self.last_large_image.as_deref() {
            if !url.is_empty() {
                activity = activity.assets(Assets::new().large_image(url));
            }
        }

        if !self.last_buttons.is_empty() {
            let buttons: Vec<Button> = self
                .last_buttons
                .iter()
                .map(|b| Button::new(&b.label, &b.url))
                .collect();
            activity = activity.buttons(buttons);
        }

        if self.last_duration_sec > 0 && !self.last_paused {
            let now = now_sec();
            let start = now - self.last_position_sec;
            let end = start + self.last_duration_sec;
            activity = activity.timestamps(Timestamps::new().start(start).end(end));
        }

        let client = self.client.as_mut().ok_or_else(|| "Discord client unavailable".to_string())?;
        if client.set_activity(activity).is_err() {
            self.client = None;
            return Err("Discord RPC set_activity failed".to_string());
        }
        Ok(())
    }
}

fn map_activity_type(value: u8) -> ActivityType {
    match value {
        0 => ActivityType::Playing,
        2 => ActivityType::Listening,
        5 => ActivityType::Competing,
        _ => ActivityType::Watching,
    }
}

fn now_sec() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

async fn handle_connection(
    stream: TcpStream,
    rpc: Arc<Mutex<RpcState>>,
    active_clients: Arc<AtomicUsize>,
) {
    active_clients.fetch_add(1, Ordering::SeqCst);

    let ws_stream = match accept_async(stream).await {
        Ok(ws) => ws,
        Err(err) => {
            eprintln!("[rpc-app] websocket handshake failed: {err}");
            active_clients.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };

    let (mut write, mut read) = ws_stream.split();

    while let Some(msg) = read.next().await {
        let msg = match msg {
            Ok(Message::Text(text)) => text,
            Ok(Message::Close(_)) | Err(_) => break,
            _ => continue,
        };

        let parsed: BridgeMessage = match serde_json::from_str(&msg) {
            Ok(v) => v,
            Err(err) => {
                eprintln!("[rpc-app] invalid json: {err}");
                continue;
            }
        };

        let response = match parsed.kind.as_str() {
            "ping" => r#"{"v":1,"type":"ack"}"#.to_string(),
            "clear" => {
                let result = rpc.lock().map(|mut s| s.clear());
                match result {
                    Ok(Ok(_)) => r#"{"v":1,"type":"ack"}"#.to_string(),
                    Ok(Err(err)) => format!(r#"{{"v":1,"type":"error","message":"{err}"}}"#),
                    Err(_) => r#"{"v":1,"type":"error","message":"lock poisoned"}"#.to_string(),
                }
            }
            "presence" => {
                let payload: PresencePayload = match parsed.payload {
                    Some(v) => match serde_json::from_value(v) {
                        Ok(p) => p,
                        Err(err) => {
                            eprintln!("[rpc-app] bad presence payload: {err}");
                            continue;
                        }
                    },
                    None => continue,
                };
                let result = rpc.lock().map(|mut s| s.set_presence(payload));
                match result {
                    Ok(Ok(_)) => r#"{"v":1,"type":"ack"}"#.to_string(),
                    Ok(Err(err)) => format!(r#"{{"v":1,"type":"error","message":"{err}"}}"#),
                    Err(_) => r#"{"v":1,"type":"error","message":"lock poisoned"}"#.to_string(),
                }
            }
            "update" => {
                let payload: UpdatePayload = match parsed.payload {
                    Some(v) => match serde_json::from_value(v) {
                        Ok(p) => p,
                        Err(err) => {
                            eprintln!("[rpc-app] bad update payload: {err}");
                            continue;
                        }
                    },
                    None => continue,
                };
                let result = rpc.lock().map(|mut s| s.update(payload));
                match result {
                    Ok(Ok(_)) => r#"{"v":1,"type":"ack"}"#.to_string(),
                    Ok(Err(err)) => format!(r#"{{"v":1,"type":"error","message":"{err}"}}"#),
                    Err(_) => r#"{"v":1,"type":"error","message":"lock poisoned"}"#.to_string(),
                }
            }
            _ => r#"{"v":1,"type":"error","message":"unknown type"}"#.to_string(),
        };

        if write.send(Message::Text(response)).await.is_err() {
            break;
        }
    }

    active_clients.fetch_sub(1, Ordering::SeqCst);
}

pub struct RpcServerHandle {
    pub rpc: Arc<Mutex<RpcState>>,
    pub active_clients: Arc<AtomicUsize>,
}

pub async fn run_rpc_server(client_id: String, port: u16) -> RpcServerHandle {
    let rpc = Arc::new(Mutex::new(RpcState::new(client_id)));
    let active_clients = Arc::new(AtomicUsize::new(0));

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr)
        .await
        .expect("Failed to bind WebSocket port");

    println!("Pegalica RPC bridge listening on ws://127.0.0.1:{port}");

    let rpc_accept = Arc::clone(&rpc);
    let clients_accept = Arc::clone(&active_clients);

    tokio::spawn(async move {
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("[rpc-app] accept failed: {err}");
                    continue;
                }
            };
            let rpc_clone = Arc::clone(&rpc_accept);
            let clients_clone = Arc::clone(&clients_accept);
            tokio::spawn(handle_connection(stream, rpc_clone, clients_clone));
        }
    });

    RpcServerHandle {
        rpc,
        active_clients,
    }
}
