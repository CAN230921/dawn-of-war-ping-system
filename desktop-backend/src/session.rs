use crate::{
    relay::RelayError,
    routing::{self, RelayRoute},
    Marker,
};
use serde::Serialize;
use thiserror::Error;
use tokio::{
    sync::{mpsc, oneshot, Mutex},
    task::JoinHandle,
};

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoomEvent {
    Ping {
        #[serde(flatten)]
        marker: Marker,
    },
    Disconnected {
        error: Option<String>,
    },
}

#[derive(Debug, Error)]
pub enum SessionError {
    #[error(transparent)]
    Relay(#[from] RelayError),
    #[error("leave the current room before joining another")]
    AlreadyJoined,
    #[error("there is no connected room")]
    NotConnected,
    #[error("ping queue is full")]
    Busy,
}

#[derive(Default)]
pub struct RoomState {
    active: Mutex<Option<ActiveRoom>>,
}

struct OutgoingPing {
    marker: Marker,
    result: oneshot::Sender<Result<(), SessionError>>,
}

struct ActiveRoom {
    pings: mpsc::Sender<OutgoingPing>,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl RoomState {
    pub async fn join(
        &self,
        origin: &str,
        invite: &str,
        emit: impl FnMut(RoomEvent) -> bool + Send + 'static,
    ) -> Result<RelayRoute, SessionError> {
        self.join_with_routing(origin, invite, true, emit).await
    }

    pub(crate) async fn join_with_routing(
        &self,
        origin: &str,
        invite: &str,
        automatic: bool,
        mut emit: impl FnMut(RoomEvent) -> bool + Send + 'static,
    ) -> Result<RelayRoute, SessionError> {
        let mut active = self.active.lock().await;
        if active.as_ref().is_some_and(|room| !room.task.is_finished()) {
            return Err(SessionError::AlreadyJoined);
        }
        let (mut connection, route) = routing::connect(origin, invite, automatic).await?;
        let (pings, mut pending) = mpsc::channel::<OutgoingPing>(8);
        let (stop, mut stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let error = loop {
                tokio::select! {
                    _ = &mut stopped => {
                        connection.close().await;
                        return;
                    }
                    outgoing = pending.recv() => {
                        let Some(ping) = outgoing else { return };
                        match connection.send_ping(ping.marker).await {
                            Ok(()) => { let _ = ping.result.send(Ok(())); }
                            Err(error) => {
                                let message = error.to_string();
                                let _ = ping.result.send(Err(error.into()));
                                break Some(message);
                            }
                        }
                    }
                    incoming = connection.next_ping() => match incoming {
                        Ok(Some(marker)) => {
                            if !emit(RoomEvent::Ping { marker }) {
                                connection.close().await;
                                return;
                            }
                        }
                        Ok(None) => break None,
                        Err(error) => break Some(error.to_string()),
                    }
                }
            };
            let _ = emit(RoomEvent::Disconnected { error });
        });
        *active = Some(ActiveRoom { pings, stop, task });
        Ok(route)
    }

    pub async fn send(&self, marker: impl Into<Marker>) -> Result<(), SessionError> {
        let marker = marker.into();
        if !marker.is_valid() {
            return Err(RelayError::InvalidMarker.into());
        }
        let (result, response) = oneshot::channel();
        {
            let active = self.active.lock().await;
            let room = active.as_ref().ok_or(SessionError::NotConnected)?;
            room.pings
                .try_send(OutgoingPing { marker, result })
                .map_err(|error| match error {
                    mpsc::error::TrySendError::Full(_) => SessionError::Busy,
                    mpsc::error::TrySendError::Closed(_) => SessionError::NotConnected,
                })?;
        }
        response.await.map_err(|_| SessionError::NotConnected)?
    }

    pub async fn leave(&self) {
        let mut active = self.active.lock().await;
        if let Some(room) = active.take() {
            let _ = room.stop.send(());
            let _ = room.task.await;
        }
    }
}
