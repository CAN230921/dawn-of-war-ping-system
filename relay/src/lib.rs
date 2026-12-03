use dow4_protocol::{bearer_invite, Ping, MAX_MESSAGE_BYTES, ROOM_PATH};
use serde::{Deserialize, Serialize};
use worker::*;

const MAX_PEERS: usize = 6;
const MIN_PING_INTERVAL_MS: u64 = 200;

#[event(fetch)]
pub async fn main(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    if request.method() != Method::Get {
        let response = Response::error("GET required", 405)?;
        response.headers().set("Allow", "GET")?;
        return Ok(response);
    }
    match request.path().as_str() {
        "/healthz" => return Response::ok("ok"),
        ROOM_PATH => (),
        _ => return Response::error("Not found", 404),
    }

    let headers = request.headers();
    let authorization = headers.get("Authorization")?.unwrap_or_default();
    let Some(invite) = bearer_invite(&authorization) else {
        return Response::error("Valid invite required", 401);
    };
    let upgrade = headers.get("Upgrade")?.unwrap_or_default();
    if !upgrade.eq_ignore_ascii_case("websocket") {
        let response = Response::error("WebSocket required", 426)?;
        response.headers().set("Upgrade", "websocket")?;
        return Ok(response);
    }

    let namespace = env.durable_object("ROOMS")?;
    let room = namespace.id_from_name(invite)?.get_stub()?;
    room.fetch_with_request(request).await
}

#[derive(Deserialize, Serialize)]
struct Peer {
    last_ping_ms: Option<u64>,
}

#[durable_object]
pub struct Room {
    state: State,
}

impl DurableObject for Room {
    fn new(state: State, _env: Env) -> Self {
        Self { state }
    }

    async fn fetch(&self, _request: Request) -> Result<Response> {
        let members = self.state.get_websockets();
        if members.len() >= MAX_PEERS {
            return Response::error("Room is full", 409);
        }

        let pair = WebSocketPair::new()?;
        self.state.accept_web_socket(&pair.server);
        pair.server
            .serialize_attachment(&Peer { last_ping_ms: None })?;
        Response::from_websocket(pair.client)
    }

    async fn websocket_message(
        &self,
        socket: WebSocket,
        message: WebSocketIncomingMessage,
    ) -> Result<()> {
        let WebSocketIncomingMessage::String(text) = message else {
            return socket.close(Some(1003), Some("Use a text frame"));
        };
        if text.len() > MAX_MESSAGE_BYTES {
            return socket.close(Some(1009), Some("Message exceeds 1 KiB"));
        }
        if !serde_json::from_str::<Ping>(&text).is_ok_and(|ping| ping.is_valid()) {
            return socket.close(Some(1008), Some("Invalid ping"));
        }

        let Some(mut peer) = socket.deserialize_attachment::<Peer>()? else {
            return socket.close(Some(1011), Some("Missing connection state"));
        };
        let now = Date::now().as_millis();
        if peer
            .last_ping_ms
            .is_some_and(|last| now.saturating_sub(last) < MIN_PING_INTERVAL_MS)
        {
            return Ok(());
        }
        peer.last_ping_ms = Some(now);
        socket.serialize_attachment(&peer)?;

        for teammate in self.state.get_websockets() {
            if teammate != socket {
                // A disconnected peer must not prevent delivery to the remaining peers.
                let _ = teammate.send_with_str(&text);
            }
        }
        Ok(())
    }

    async fn websocket_close(
        &self,
        socket: WebSocket,
        code: usize,
        reason: String,
        _clean: bool,
    ) -> Result<()> {
        match code {
            // There is no peer handshake to complete after an abnormal disconnect.
            1006 => Ok(()),
            1000..=1003 | 1007..=1014 | 3000..=4999 => {
                socket.close(Some(code as u16), Some(reason))
            }
            _ => socket.close(None, None::<&str>),
        }
    }

    async fn websocket_error(&self, socket: WebSocket, _error: Error) -> Result<()> {
        let _ = socket.close(Some(1011), Some("Connection error"));
        Ok(())
    }
}
