use dow4_protocol::{valid_invite, Marker, Ping, MAX_MESSAGE_BYTES, ROOM_PATH};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use thiserror::Error;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{
        client::IntoClientRequest,
        http::header::{HeaderValue, AUTHORIZATION},
        protocol::WebSocketConfig,
        Error as SocketError, Message,
    },
    MaybeTlsStream, WebSocketStream,
};
use url::{Host, Url};

#[derive(Debug, Error)]
pub enum RelayError {
    #[error("relay must be a wss:// origin, or a loopback ws:// origin for development")]
    InvalidOrigin,
    #[error("invite must have 32 hexadecimal characters")]
    InvalidInvite,
    #[error("invalid marker coordinates, sender name, or color")]
    InvalidMarker,
    #[error("the system random number generator is unavailable")]
    RandomUnavailable,
    #[error("the relay connection timed out")]
    Timeout,
    #[error("the relay rejected the room with HTTP {0}")]
    Rejected(u16),
    #[error("the relay disconnected ({code}): {reason}")]
    Closed { code: u16, reason: String },
    #[error("the relay sent an invalid ping")]
    InvalidMessage,
    #[error("WebSocket error: {0}")]
    Socket(String),
}

impl From<SocketError> for RelayError {
    fn from(error: SocketError) -> Self {
        match error {
            SocketError::Http(response) => Self::Rejected(response.status().as_u16()),
            other => Self::Socket(other.to_string()),
        }
    }
}

pub fn new_invite() -> Result<String, RelayError> {
    const HEX: &[u8] = b"0123456789abcdef";
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| RelayError::RandomUnavailable)?;
    Ok(random
        .iter()
        .flat_map(|byte| {
            [
                HEX[(byte >> 4) as usize] as char,
                HEX[(byte & 15) as usize] as char,
            ]
        })
        .collect())
}

pub(crate) fn room_url(origin: &str) -> Result<Url, RelayError> {
    let mut url = Url::parse(origin).map_err(|_| RelayError::InvalidOrigin)?;
    let loopback = match url.host() {
        Some(Host::Domain("localhost")) => true,
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        _ => false,
    };
    let secure_scheme = url.scheme() == "wss" || (url.scheme() == "ws" && loopback);
    if !secure_scheme
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(RelayError::InvalidOrigin);
    }
    url.set_path(ROOM_PATH);
    Ok(url)
}

pub struct RoomConnection {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl RoomConnection {
    pub async fn connect(origin: &str, invite: &str) -> Result<Self, RelayError> {
        let invite = invite.trim().to_ascii_lowercase();
        if !valid_invite(&invite) {
            return Err(RelayError::InvalidInvite);
        }

        let mut request = room_url(origin)?.as_str().into_client_request()?;
        let mut token = HeaderValue::from_str(&format!("Bearer {invite}"))
            .map_err(|_| RelayError::InvalidInvite)?;
        token.set_sensitive(true);
        request.headers_mut().insert(AUTHORIZATION, token);

        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE_BYTES))
            .max_frame_size(Some(MAX_MESSAGE_BYTES));
        let (socket, _) = timeout(
            Duration::from_secs(8),
            connect_async_with_config(request, Some(config), true),
        )
        .await
        .map_err(|_| RelayError::Timeout)??;
        Ok(Self { socket })
    }

    pub async fn send_ping(&mut self, marker: impl Into<Marker>) -> Result<(), RelayError> {
        let marker = marker.into();
        if !marker.is_valid() {
            return Err(RelayError::InvalidMarker);
        }
        let payload =
            serde_json::to_string(&Ping::new(marker)).map_err(|_| RelayError::InvalidMarker)?;
        timeout(
            Duration::from_secs(3),
            self.socket.send(Message::Text(payload.into())),
        )
        .await
        .map_err(|_| RelayError::Timeout)??;
        Ok(())
    }

    pub async fn next_ping(&mut self) -> Result<Option<Marker>, RelayError> {
        while let Some(message) = self.socket.next().await {
            match message? {
                Message::Text(payload) => {
                    return serde_json::from_str::<Ping>(&payload)
                        .ok()
                        .and_then(Ping::into_marker)
                        .map(Some)
                        .ok_or(RelayError::InvalidMessage);
                }
                Message::Close(frame) => {
                    // tungstenite queues the reply when it reads the close frame.
                    let _ = timeout(Duration::from_millis(250), self.socket.flush()).await;
                    if let Some(frame) = frame {
                        let code = u16::from(frame.code);
                        if code != 1000 && code != 1001 {
                            return Err(RelayError::Closed {
                                code,
                                reason: frame.reason.to_string(),
                            });
                        }
                    }
                    return Ok(None);
                }
                Message::Ping(_) => self.socket.flush().await?,
                Message::Pong(_) => (),
                _ => return Err(RelayError::InvalidMessage),
            }
        }
        Ok(None)
    }

    pub async fn close(&mut self) {
        let _ = timeout(Duration::from_millis(250), self.socket.close(None)).await;
    }
}
