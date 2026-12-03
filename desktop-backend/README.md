# Tauri v2 客户端后端

这个 Rust crate 提供房间连接、标点的收发和坐标换算。前端通过 Tauri 命令调用，转发地址从应用设置传入。

## 接入 Tauri

在同级 `src-tauri/Cargo.toml` 的 `[dependencies]` 加入：

```toml
dow4-desktop-backend = { path = "../desktop-backend", features = ["tauri-api"] }
```

在现有 Tauri builder 上管理房间状态，并在同一个 `generate_handler!` 中注册命令：

```rust
use dow4_desktop_backend::{session::RoomState, tauri_api};

tauri::Builder::default()
    .manage(RoomState::default())
    .invoke_handler(tauri::generate_handler![
        tauri_api::make_room_invite,
        tauri_api::join_room,
        tauri_api::leave_room,
        tauri_api::send_room_ping,
        tauri_api::project_viewport_click,
        tauri_api::project_minimap_click,
        tauri_api::place_minimap_ping,
    ]);
```

## 界面调用约定

建房时先 `await invoke<string>('make_room_invite')`，再用生成的邀请码加入。队友使用同一条线路和邀请码，换地图时可以继续使用房间。

```ts
import { Channel, invoke } from '@tauri-apps/api/core';

type Point = { x: number; y: number };
type RoomEvent =
  | { type: 'ping'; point: Point; sender?: string; color?: string }
  | { type: 'disconnected'; error: string | null };

const events = new Channel<RoomEvent>();
events.onmessage = event => handleRoomEvent(event);
await invoke('join_room', { relayOrigin, invite, events });
```

项目默认 Cloudflare 地址开启自动选路。客户端对杭州入口发一次无登录信息的 `HEAD /v1/route`。返回 `CN` 时加入杭州房间，其他地区或探测失败时连接 Cloudflare。两条线路的房间独立，已识别为大陆的会话在杭州连接失败时提示错误。`join_room` 返回实际连上的 `aliyun`、`cloudflare` 或 `custom`。传入 `automatic: false` 可直接使用指定地址。

- `project_viewport_click({ position, viewport, footprint, minimap })` 把主画面点击转成 `[0,1]` 地图坐标。`viewport` 按屏幕左上、右上、右下、左下传入，`footprint` 按相同顺序传每个视口角落在小地图上的投影。视角框缺角时不调用此命令。
- `project_minimap_click({ position, minimap })` 允许直接点小地图。`minimap` 四角按地图坐标 `(0,0)`、`(1,0)`、`(1,1)`、`(0,1)` 传入。两端约定同一套地图方向。菱形的角按地图轴编号，具体落在屏幕哪一边取决于地图朝向。
- 用同一个像素坐标系传四角和点击，例如同一游戏窗口内的物理像素。换算失败会返回 `null`，界面可提示重新校准或切换到小地图标点。
- `send_room_ping({ point, sender, color })` 发送坐标和可选的呼号、颜色，返回成功意味着 WebSocket 已写出。收到队友的 `ping` 后，用 `place_minimap_ping({ point, minimap })` 换算到自己的小地图，并使用消息附带的样式。
- `leave_room` 结束会话。收到 `disconnected` 后可以用同一邀请码再次调用 `join_room`。新会话从实时消息开始。

当前接口接收已校准的四角。Windows 游戏窗口采集、视角框自动识别和正式版校准需要实机帧验证。

## 转发接口

客户端连接 `GET /v1/room` 并升级为 WebSocket。升级请求用 `Authorization: Bearer <32 位小写十六进制邀请码>`。地址使用 `wss://`，本机开发可用回环 `ws://`。

双向标点消息是最多 1 KiB 的 UTF-8 JSON 文本帧：

```json
{"v":1,"event":"ping","x":0.25,"y":0.75,"sender":"火力小队","color":"#38bdf8"}
```

转发端将事件广播给同房间的其他连接。`sender` 和 `color` 是可选字段，分别使用最多 16 个 Unicode 字符和 `#RRGGBB`。成功连接后直接发送标点，客户端通过握手 HTTP 状态处理加入失败。

## 验证

```sh
cargo test --manifest-path desktop-backend/Cargo.toml --locked
cargo check --manifest-path desktop-backend/Cargo.toml --features tauri-api --locked
```

测试使用合成视角框验证投影，并通过本地 WebSocket 模拟中继验证两个客户端的双向标点和离房。

中继实际启动后，可以验证握手、两端收发和个人样式：

```sh
DOW4_RELAY_ORIGIN=ws://127.0.0.1:8787 cargo test --manifest-path desktop-backend/Cargo.toml --locked --test local_relay joins_real_relay_and_exchanges_two_pings -- --ignored
```
