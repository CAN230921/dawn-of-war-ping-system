use dow4_desktop_backend::{
    relay::{new_invite, RelayError, RoomConnection},
    session::{RoomEvent, RoomState, SessionError},
    MapPoint, Marker, RelayRoute,
};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::{net::TcpListener, sync::mpsc, time::timeout};
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::handshake::server::{Request, Response},
};

#[tokio::test]
async fn two_clients_can_send_receive_and_leave() {
    timeout(Duration::from_secs(8), async {
        let invite = new_invite().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("ws://{}", listener.local_addr().unwrap());
        let token = format!("Bearer {invite}");
        let server = tokio::spawn(async move {
            let inspect = |request: &Request, response: Response| {
                assert_eq!(request.uri().path(), "/v1/room");
                assert!(request.uri().query().is_none());
                assert_eq!(request.headers()["authorization"], token);
                assert!(request.headers().get("x-map-id").is_none());
                Ok(response)
            };
            let mut first = accept_hdr_async(listener.accept().await.unwrap().0, inspect).await.unwrap();
            let mut second = accept_hdr_async(listener.accept().await.unwrap().0, inspect).await.unwrap();

            let ping = first.next().await.unwrap().unwrap();
            assert_eq!(ping.to_text().unwrap(), r#"{"v":1,"event":"ping","x":0.25,"y":0.75}"#);
            second.send(ping).await.unwrap();
            first.send(second.next().await.unwrap().unwrap()).await.unwrap();
            assert!(first.next().await.unwrap().unwrap().is_close());
            second.close(None).await.unwrap();
        });

        let (first_event, mut first_events) = mpsc::unbounded_channel();
        let first = RoomState::default();
        first.join(&origin, &invite.to_ascii_uppercase(), move |event| first_event.send(event).is_ok()).await.unwrap();
        assert!(matches!(first.join(&origin, &invite, |_| true).await, Err(SessionError::AlreadyJoined)));

        let (second_event, mut second_events) = mpsc::unbounded_channel();
        let second = RoomState::default();
        second.join(&origin, &invite, move |event| second_event.send(event).is_ok()).await.unwrap();
        let first_ping = MapPoint { x: 0.25, y: 0.75 };
        let second_ping = Marker {
            point: MapPoint { x: 0.6, y: 0.3 },
            sender: Some("火力小队".into()),
            color: Some("#38bdf8".into()),
        };
        let mut invalid = second_ping.clone();
        invalid.sender = Some("甲".repeat(17));
        assert!(matches!(second.send(invalid).await, Err(SessionError::Relay(RelayError::InvalidMarker))));
        first.send(first_ping).await.unwrap();
        assert!(matches!(second_events.recv().await, Some(RoomEvent::Ping { marker }) if marker == Marker::from(first_ping)));
        second.send(second_ping).await.unwrap();
        let event = first_events.recv().await.unwrap();
        assert_eq!(serde_json::to_value(event).unwrap(), serde_json::json!({
            "type": "ping", "point": { "x": 0.6, "y": 0.3 }, "sender": "火力小队", "color": "#38bdf8"
        }));
        first.leave().await;
        assert!(matches!(first.send(first_ping).await, Err(SessionError::NotConnected)));
        assert!(matches!(second_events.recv().await, Some(RoomEvent::Disconnected { error: None })));
        second.leave().await;
        server.await.unwrap();
    }).await.unwrap();
}

#[tokio::test]
async fn rejects_insecure_remote_origins_before_connecting() {
    let invite = new_invite().unwrap();
    assert!(matches!(
        RoomConnection::connect("ws://example.com", &invite).await,
        Err(RelayError::InvalidOrigin)
    ));
    assert!(matches!(
        RoomConnection::connect("wss://example.com?token=secret", &invite).await,
        Err(RelayError::InvalidOrigin)
    ));
}

#[tokio::test]
#[ignore = "requires a running relay; set DOW4_RELAY_ORIGIN"]
async fn joins_real_relay_and_exchanges_two_pings() {
    timeout(Duration::from_secs(12), async {
        let origin = std::env::var("DOW4_RELAY_ORIGIN").expect("set DOW4_RELAY_ORIGIN");
        let invite = new_invite().unwrap();
        let mut first = RoomConnection::connect(&origin, &invite).await.unwrap();
        let mut second = RoomConnection::connect(&origin, &invite).await.unwrap();
        let first_ping = MapPoint { x: 0.25, y: 0.75 };
        let second_ping = Marker {
            point: MapPoint { x: 0.6, y: 0.3 },
            sender: Some("甲".repeat(16)),
            color: Some("#E0B45A".into()),
        };
        first.send_ping(first_ping).await.unwrap();
        assert_eq!(second.next_ping().await.unwrap(), Some(first_ping.into()));
        second.send_ping(second_ping.clone()).await.unwrap();
        assert_eq!(first.next_ping().await.unwrap(), Some(second_ping));
        first.close().await;
        second.close().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "requires the production endpoints and an expected route"]
async fn automatic_route_matches_current_egress() {
    let expected = match std::env::var("DOW4_EXPECTED_ROUTE").as_deref() {
        Ok("aliyun") => RelayRoute::Aliyun,
        Ok("cloudflare") => RelayRoute::Cloudflare,
        _ => panic!("set DOW4_EXPECTED_ROUTE to aliyun or cloudflare"),
    };
    let state = RoomState::default();
    let result = state
        .join(
            "wss://dow4-team-ping-relay.dow4ping.workers.dev",
            &new_invite().unwrap(),
            |_| true,
        )
        .await
        .unwrap();
    assert_eq!(result, expected);
    state.leave().await;
}
