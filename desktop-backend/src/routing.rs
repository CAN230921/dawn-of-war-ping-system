use crate::relay::{room_url, RelayError, RoomConnection};
use serde::Serialize;
use std::{sync::OnceLock, time::Duration};

const WORKER_HOST: &str = "dow4-team-ping-relay.dow4ping.workers.dev";
const ALIYUN_ORIGIN: &str = "wss://dow4-ping.canserve.top";
const ALIYUN_PROBE: &str = "https://dow4-ping.canserve.top/v1/route";
const COUNTRY_HEADER: &str = "x-dow4-country";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RelayRoute {
    Cloudflare,
    Aliyun,
    Custom,
}

pub async fn connect(
    origin: &str,
    invite: &str,
    automatic: bool,
) -> Result<(RoomConnection, RelayRoute), RelayError> {
    let url = room_url(origin)?;
    let route = match (url.host_str(), url.port()) {
        (Some(WORKER_HOST), None) => RelayRoute::Cloudflare,
        (Some("dow4-ping.canserve.top"), None) => RelayRoute::Aliyun,
        _ => RelayRoute::Custom,
    };
    if !automatic || route != RelayRoute::Cloudflare {
        return RoomConnection::connect(origin, invite)
            .await
            .map(|connection| (connection, route));
    }
    connect_project(origin, ALIYUN_ORIGIN, ALIYUN_PROBE, invite).await
}

async fn connect_project(
    direct_origin: &str,
    aliyun_origin: &str,
    probe: &str,
    invite: &str,
) -> Result<(RoomConnection, RelayRoute), RelayError> {
    if is_mainland(probe).await {
        return RoomConnection::connect(aliyun_origin, invite)
            .await
            .map(|connection| (connection, RelayRoute::Aliyun));
    }

    RoomConnection::connect(direct_origin, invite)
        .await
        .map(|connection| (connection, RelayRoute::Cloudflare))
}

async fn is_mainland(probe: &str) -> bool {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    let Some(client) = CLIENT.get_or_init(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(3))
            .build()
            .ok()
    }) else {
        return false;
    };
    let Ok(response) = client.head(probe).send().await else {
        return false;
    };
    response.status() == reqwest::StatusCode::NO_CONTENT
        && response
            .headers()
            .get(COUNTRY_HEADER)
            .is_some_and(|country| country == "CN")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::new_invite;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    async fn probe_at(country: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut connection, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(connection.read_u8().await.unwrap());
            }
            let request = String::from_utf8(request).unwrap();
            assert!(request.starts_with("HEAD /v1/route HTTP/1.1\r\n"));
            assert!(!request.to_ascii_lowercase().contains("authorization"));
            let response = format!("HTTP/1.1 204 No Content\r\nX-DoW4-Country: {country}\r\nX-DoW4-Relay: ready\r\nConnection: close\r\n\r\n");
            connection.write_all(response.as_bytes()).await.unwrap();
        });
        format!("http://{addr}/v1/route")
    }

    async fn local_relay() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (connection, _) = listener.accept().await.unwrap();
            let _ = tokio_tungstenite::accept_async(connection).await.unwrap();
        });
        format!("ws://{addr}")
    }

    #[tokio::test]
    async fn selects_aliyun_only_when_probe_matches_mainland() {
        let invite = new_invite().unwrap();
        let unused = "ws://127.0.0.1:0";
        let region = probe_at("CN").await;
        let aliyun = local_relay().await;
        let (_, route) = connect_project(unused, &aliyun, &region, &invite)
            .await
            .unwrap();
        assert_eq!(route, RelayRoute::Aliyun);

        let region = probe_at("OTHER").await;
        let cloudflare = local_relay().await;
        let (_, route) = connect_project(&cloudflare, unused, &region, &invite)
            .await
            .unwrap();
        assert_eq!(route, RelayRoute::Cloudflare);
    }

    #[tokio::test]
    async fn keeps_mainland_rooms_on_aliyun_even_when_unavailable() {
        let invite = new_invite().unwrap();
        let region = probe_at("CN").await;
        let cloudflare = local_relay().await;
        let result = connect_project(&cloudflare, "ws://127.0.0.1:0", &region, &invite).await;
        assert!(matches!(result, Err(RelayError::Socket(_))));
    }
}
