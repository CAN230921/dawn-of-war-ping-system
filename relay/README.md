# 战争黎明 4 标点中继

Rust Worker 用 Cloudflare Durable Objects 的 SQLite 模式，每个邀请码对应一个房间，支持 Workers Free。WebSocket 连接可休眠，标点在线转发，房间不会保留历史标点。 [Cloudflare 免费档](https://developers.cloudflare.com/durable-objects/platform/pricing/) · [WebSocket 休眠](https://developers.cloudflare.com/durable-objects/best-practices/websockets/)

## 公网中继

客户端的中继服务器地址填写 `wss://dow4-team-ping-relay.dow4ping.workers.dev`。 [健康检查](https://dow4-team-ping-relay.dow4ping.workers.dev/healthz)

## 本地启动与测试

准备 Rust stable 和 Node.js 22.12 或更新版本。在 `relay` 目录运行：

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.9.0 --locked
npx --yes wrangler@4.170.0 dev --local --ip 127.0.0.1 --port 8787
```

在另一个终端的 `relay` 目录运行 `node --test test/relay.test.mjs`。客户端的 `relayOrigin` 填 `ws://127.0.0.1:8787`。

## 客户端协议

- `GET /healthz` 返回 `200 ok`。
- 连接 `GET /v1/room` 时使用 WebSocket 升级，并发送 `Authorization: Bearer <邀请码>`。客户端用加密随机源生成 16 字节邀请码，编码为 32 个小写十六进制字符。
- 每条中继线路按邀请码独立建立房间，每房最多 6 个连接，换地图可继续使用同一个房间。
- 标点使用最多 1024 字节的 JSON 文本消息。`x`、`y` 在 `[0, 1]`，`v` 为 `1`，`event` 为 `ping`。可选的 `sender` 最多 16 个 Unicode 字符，`color` 使用 `#RRGGBB`。每个连接每 200 毫秒最多广播一次，跳过发送者。

```json
{"v":1,"event":"ping","x":0.63,"y":0.27,"sender":"火力小队","color":"#38bdf8"}
```

握手错误使用 HTTP `401`（邀请码）、`409`（房间已满）和 `426`（缺少 WebSocket 升级）。连接内的二进制、非法 JSON 或字段、超限消息分别以 `1003`、`1008`、`1009` 关闭。

## 独立运行杭州版

`native/src/main.rs` 实现了本机 WebSocket 中继，与 Worker 共用协议定义。构建并运行时只需部署生成的 `dow4-aliyun-relay` 可执行文件，默认监听 `127.0.0.1:18134`。公网使用已有 HTTPS 反代。

```sh
cargo build --release --locked --manifest-path native/Cargo.toml
./native/target/release/dow4-aliyun-relay
```

部署模板见 [阿里云入口说明](../infra/aliyun/README.md)。

## 部署到 Cloudflare

在 `relay` 目录登录 Wrangler 后部署：

```sh
npx --yes wrangler@4.170.0 login
npx --yes wrangler@4.170.0 deploy
```

若已通过环境变量 `CLOUDFLARE_API_TOKEN` 配置部署授权，可直接运行 `deploy`。部署成功后，将 Wrangler 输出的 HTTPS 地址换成 `wss://` 并用作客户端 `relayOrigin`。运行测试时可将 `RELAY_URL` 设为线上 HTTPS 地址。
