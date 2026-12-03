use axum::{
    extract::{
        ws::{
            rejection::WebSocketUpgradeRejection, CloseFrame, Message, Utf8Bytes, WebSocket,
            WebSocketUpgrade,
        },
        State,
    },
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get},
    Router,
};
use dow4_protocol::{bearer_invite, Ping, MAX_MESSAGE_BYTES, ROOM_PATH};
use futures_util::SinkExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{net::TcpListener, sync::broadcast, time::timeout};

const MAX_PEERS: usize = 6;
const MAX_CONNECTIONS: usize = 96;
const MIN_PING_INTERVAL: Duration = Duration::from_millis(200);

type Error = (StatusCode, &'static str);
type Broadcast = (u64, Utf8Bytes);
type Hub = Arc<Mutex<Rooms>>;

#[derive(Default)]
struct Rooms {
    rooms: HashMap<String, Room>,
    next_peer: u64,
    connected: usize,
}

struct Room {
    connected: usize,
    pings: broadcast::Sender<Broadcast>,
}

struct Peer {
    hub: Hub,
    invite: String,
    id: u64,
    publish: broadcast::Sender<Broadcast>,
    incoming: broadcast::Receiver<Broadcast>,
}

impl Peer {
    fn join(hub: Hub, invite: &str) -> Result<Self, Error> {
        let mut rooms = hub.lock().expect("room lock");
        if rooms.connected >= MAX_CONNECTIONS {
            return Err((StatusCode::SERVICE_UNAVAILABLE, "Relay is full"));
        }
        let room = rooms
            .rooms
            .entry(invite.to_string())
            .or_insert_with(|| Room {
                connected: 0,
                pings: broadcast::channel(32).0,
            });
        if room.connected >= MAX_PEERS {
            return Err((StatusCode::CONFLICT, "Room is full"));
        }
        room.connected += 1;
        let publish = room.pings.clone();
        let incoming = publish.subscribe();
        let id = rooms.next_peer;
        rooms.next_peer = id.wrapping_add(1);
        rooms.connected += 1;
        drop(rooms);
        Ok(Self {
            hub,
            invite: invite.to_string(),
            id,
            publish,
            incoming,
        })
    }

    async fn run(mut self, mut socket: WebSocket) {
        let mut last = None::<Instant>;
        loop {
            tokio::select! {
                incoming = socket.recv() => match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if text.len() > MAX_MESSAGE_BYTES {
                            close(&mut socket, 1009, "Message exceeds 1 KiB").await;
                            return;
                        }
                        if !serde_json::from_str::<Ping>(&text).is_ok_and(|ping| ping.is_valid()) {
                            close(&mut socket, 1008, "Invalid ping").await;
                            return;
                        }
                        let now = Instant::now();
                        if last.is_none_or(|last| now.duration_since(last) >= MIN_PING_INTERVAL) {
                            last = Some(now);
                            let _ = self.publish.send((self.id, text));
                        }
                    }
                    Some(Ok(Message::Binary(_))) => {
                        close(&mut socket, 1003, "Use a text frame").await;
                        return;
                    }
                    Some(Ok(Message::Close(_))) => {
                        // tungstenite queues a reply when it reads the peer's close frame.
                        let _ = timeout(Duration::from_secs(1), socket.flush()).await;
                        return;
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => (),
                    _ => return,
                },
                outgoing = self.incoming.recv() => match outgoing {
                    Ok((sender, text)) if sender != self.id => {
                        if !matches!(timeout(Duration::from_secs(3), socket.send(Message::Text(text))).await, Ok(Ok(()))) {
                            return;
                        }
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => (),
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let mut rooms = self.hub.lock().expect("room lock");
        rooms.connected -= 1;
        let room = rooms.rooms.get_mut(&self.invite).expect("registered room");
        room.connected -= 1;
        if room.connected == 0 {
            rooms.rooms.remove(&self.invite);
        }
    }
}

async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let message = Message::Close(Some(CloseFrame {
        code,
        reason: reason.into(),
    }));
    let _ = timeout(Duration::from_secs(1), socket.send(message)).await;
}

async fn room(
    State(hub): State<Hub>,
    method: Method,
    headers: HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response, Error> {
    if method != Method::GET {
        return Ok((
            StatusCode::METHOD_NOT_ALLOWED,
            [(header::ALLOW, "GET")],
            "GET required",
        )
            .into_response());
    }
    let invite = headers
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok())
        .and_then(bearer_invite)
        .ok_or((StatusCode::UNAUTHORIZED, "Valid invite required"))?;
    let Ok(upgrade) = upgrade else {
        return Ok((
            StatusCode::UPGRADE_REQUIRED,
            [(header::UPGRADE, "websocket")],
            "WebSocket required",
        )
            .into_response());
    };
    let peer = Peer::join(hub, invite)?;
    Ok(upgrade
        .read_buffer_size(4096)
        .write_buffer_size(0)
        .max_write_buffer_size(4096)
        .max_message_size(4096)
        .max_frame_size(4096)
        .on_upgrade(|socket| peer.run(socket)))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:18134").await?;
    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route(ROOM_PATH, any(room))
        .with_state(Hub::default());
    axum::serve(listener, app).await
}
