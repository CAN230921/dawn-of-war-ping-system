use serde::{Deserialize, Serialize};

pub const ROOM_PATH: &str = "/v1/room";
pub const MAX_MESSAGE_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct MapPoint {
    pub x: f64,
    pub y: f64,
}

impl MapPoint {
    pub fn is_valid(self) -> bool {
        (0.0..=1.0).contains(&self.x) && (0.0..=1.0).contains(&self.y)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Marker {
    pub point: MapPoint,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl From<MapPoint> for Marker {
    fn from(point: MapPoint) -> Self {
        Self {
            point,
            sender: None,
            color: None,
        }
    }
}

impl Marker {
    pub fn is_valid(&self) -> bool {
        self.point.is_valid() && valid_style(self.sender.as_deref(), self.color.as_deref())
    }
}

fn valid_style(sender: Option<&str>, color: Option<&str>) -> bool {
    sender.is_none_or(|name| {
        !name.trim().is_empty() && name.chars().count() <= 16 && !name.chars().any(char::is_control)
    }) && color.is_none_or(|color| {
        color
            .strip_prefix('#')
            .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
    })
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ping {
    v: u8,
    event: Event,
    x: f64,
    y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    sender: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Event {
    Ping,
}

impl Ping {
    pub fn new(marker: Marker) -> Self {
        Self {
            v: 1,
            event: Event::Ping,
            x: marker.point.x,
            y: marker.point.y,
            sender: marker.sender,
            color: marker.color,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.v == 1
            && (MapPoint {
                x: self.x,
                y: self.y,
            })
            .is_valid()
            && valid_style(self.sender.as_deref(), self.color.as_deref())
    }

    pub fn into_marker(self) -> Option<Marker> {
        self.is_valid().then_some(Marker {
            point: MapPoint {
                x: self.x,
                y: self.y,
            },
            sender: self.sender,
            color: self.color,
        })
    }
}

pub fn valid_invite(invite: &str) -> bool {
    invite.len() == 32
        && invite
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn bearer_invite(authorization: &str) -> Option<&str> {
    let (scheme, invite) = authorization.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("Bearer") && valid_invite(invite)).then_some(invite)
}
