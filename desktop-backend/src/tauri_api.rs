use crate::{
    geometry::{map_to_minimap, minimap_to_map, viewport_to_map, Point, Quad},
    relay::new_invite,
    session::{RoomEvent, RoomState},
    MapPoint, Marker, RelayRoute,
};
use tauri::{ipc::Channel, State};

#[tauri::command]
pub fn make_room_invite() -> Result<String, String> {
    new_invite().map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn join_room(
    state: State<'_, RoomState>,
    relay_origin: String,
    invite: String,
    events: Channel<RoomEvent>,
    automatic: Option<bool>,
) -> Result<RelayRoute, String> {
    state
        .join_with_routing(
            &relay_origin,
            &invite,
            automatic.unwrap_or(true),
            move |event| events.send(event).is_ok(),
        )
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn leave_room(state: State<'_, RoomState>) -> Result<(), String> {
    state.leave().await;
    Ok(())
}

#[tauri::command]
pub async fn send_room_ping(
    state: State<'_, RoomState>,
    point: MapPoint,
    sender: Option<String>,
    color: Option<String>,
) -> Result<(), String> {
    state
        .send(Marker {
            point,
            sender,
            color,
        })
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn project_viewport_click(
    position: Point,
    viewport: Quad,
    footprint: Quad,
    minimap: Quad,
) -> Option<MapPoint> {
    viewport_to_map(position, viewport, footprint, minimap)
}

#[tauri::command]
pub fn project_minimap_click(position: Point, minimap: Quad) -> Option<MapPoint> {
    minimap_to_map(position, minimap)
}

#[tauri::command]
pub fn place_minimap_ping(point: MapPoint, minimap: Quad) -> Option<Point> {
    map_to_minimap(point, minimap)
}
