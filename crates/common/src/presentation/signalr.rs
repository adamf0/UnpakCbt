use axum::Json;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::broadcast;
use uuid::Uuid;

const RECORD_SEPARATOR: char = '\u{001e}';

/// Payload broadcast over SignalR target `"ReceiveJadwalUjianUpdate"` matching C# `UjianDetailResponse`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UjianDetailBroadcast {
    pub uuid: String,
    pub no_reg: String,
    pub uuid_jadwal_ujian: Option<String>,
    pub status: String,
}

/// Wire-compatible ASP.NET Core SignalR JSON Protocol v1 Hub for `/JadwalUjianHub`.
/// Supports `@microsoft/signalr` JS/React clients via `POST /JadwalUjianHub/negotiate`
/// and WebSocket framing delimited by ASCII 0x1E (`\x1e`).
#[derive(Clone)]
pub struct SignalRHub {
    tx: broadcast::Sender<String>,
}

impl Default for SignalRHub {
    fn default() -> Self {
        Self::new()
    }
}

impl SignalRHub {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(4096);
        Self { tx }
    }

    /// Broadcasts `"ReceiveJadwalUjianUpdate"` to all connected SignalR clients.
    pub fn broadcast_jadwal_ujian_update(&self, payload: UjianDetailBroadcast) {
        let frame = format!(
            "{}{}",
            json!({
                "type": 1,
                "target": "ReceiveJadwalUjianUpdate",
                "arguments": [payload]
            }),
            RECORD_SEPARATOR
        );
        let _ = self.tx.send(frame);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.tx.subscribe()
    }
}

/// `POST /JadwalUjianHub/negotiate` — SignalR v1 negotiate response for `@microsoft/signalr`.
pub async fn negotiate_handler() -> impl IntoResponse {
    let conn_id = Uuid::new_v4().to_string();
    Json(json!({
        "negotiateVersion": 1,
        "connectionId": conn_id,
        "connectionToken": Uuid::new_v4().to_string(),
        "availableTransports": [
            {
                "transport": "WebSockets",
                "transferFormats": ["Text"]
            }
        ]
    }))
}

/// `GET /JadwalUjianHub` — WebSocket upgrade handler speaking SignalR JSON Protocol v1.
pub async fn ws_handler(ws: WebSocketUpgrade, State(hub): State<SignalRHub>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_signalr_socket(socket, hub))
}

async fn handle_signalr_socket(socket: WebSocket, hub: SignalRHub) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = hub.subscribe();
    let mut handshake_done = false;
    let mut keepalive = tokio::time::interval_at(
        tokio::time::Instant::now() + Duration::from_secs(15),
        Duration::from_secs(15),
    );
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        for raw_frame in text.split(RECORD_SEPARATOR).filter(|s| !s.trim().is_empty()) {
                            let Ok(val) = serde_json::from_str::<Value>(raw_frame) else {
                                continue;
                            };

                            if !handshake_done && val.get("protocol").is_some() {
                                handshake_done = true;
                                let ack = format!("{{}}{RECORD_SEPARATOR}");
                                if sender.send(Message::Text(ack.into())).await.is_err() {
                                    return;
                                }
                                continue;
                            }

                            let msg_type = val.get("type").and_then(Value::as_u64).unwrap_or(0);
                            match msg_type {
                                // Ping -> Pong
                                6 => {
                                    let ping = format!("{{\"type\":6}}{RECORD_SEPARATOR}");
                                    if sender.send(Message::Text(ping.into())).await.is_err() {
                                        return;
                                    }
                                }
                                // Client Invocation: `SendJadwalUjianUpdate(UjianDetailResponse)`
                                1 => {
                                    let target = val.get("target").and_then(Value::as_str).unwrap_or("");
                                    if target.eq_ignore_ascii_case("SendJadwalUjianUpdate")
                                        && let Some(first_arg) = val
                                            .get("arguments")
                                            .and_then(Value::as_array)
                                            .and_then(|arr| arr.first())
                                        && let Ok(payload) = serde_json::from_value::<UjianDetailBroadcast>(first_arg.clone())
                                    {
                                        hub.broadcast_jadwal_ujian_update(payload);
                                    }
                                }
                                // Close message
                                7 => return,
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Ping(bytes))) => {
                        if sender.send(Message::Pong(bytes)).await.is_err() {
                            return;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => return,
                    Some(Err(_)) => return,
                    _ => {}
                }
            }
            broadcast_msg = rx.recv() => {
                if !handshake_done {
                    continue;
                }
                match broadcast_msg {
                    Ok(frame) => {
                        if sender.send(Message::Text(frame.into())).await.is_err() {
                            return;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
            _ = keepalive.tick() => {
                if handshake_done {
                    let ping = format!("{{\"type\":6}}{RECORD_SEPARATOR}");
                    if sender.send(Message::Text(ping.into())).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}
