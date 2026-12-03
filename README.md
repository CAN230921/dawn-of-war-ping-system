# 战争黎明 4 · 外部联机战术标点系统 (DOW4 Tactical Ping)

零内存注入、零进程挂钩的外部透明悬浮窗（Overlay）多人联机标点工具。玩家在主地图或小地图点击标点，通过透视映射（单应性变换）换算为归一化地图坐标，再显示在队友左下角的小地图。自动选路按公网出口识别大陆网络，大陆连接杭州阿里云，其他地区连接 Cloudflare。同一队伍需使用相同线路，两个入口分别管理房间。

## 目录结构

```text
.
├── relay/                  # Cloudflare Workers (Rust + Durable Objects SQLite) 转发后端
│   └── native/             # 可独立运行的 Rust WebSocket 中继
├── protocol/               # 客户端和两个中继共用的标点协议
├── desktop-backend/        # Rust 核心库（WebSocket 会话、32位邀请码、单应性透视投影）
├── desktop-app/            # Tauri v2 桌面客户端（React + TypeScript 前端 + Rust 原生壳）
├── infra/aliyun/           # 杭州入口的 Nginx 和 systemd 部署模板
└── .github/workflows/      # GitHub Actions 自动构建 Windows .exe 工作流
```

## 快速开始

### 1. 启动本地转发端（可选）

客户端默认使用已配置的公网中继。需要在本地运行 Worker 时，在项目根目录执行以下命令：

```sh
cd relay
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.9.0 --locked
npx --yes wrangler@4.170.0 dev --local --ip 127.0.0.1 --port 8787
```

在客户端的中继设置中填写 `ws://127.0.0.1:8787`。自建公网中继见 [Cloudflare Worker](relay/README.md) 和 [杭州入口](infra/aliyun/README.md)。

### 2. 运行桌面前端

纯 Web 预览模式（支持交互沙盘和本地透视投影调试）：

```sh
cd desktop-app
npm ci
npm run dev
```

Tauri 桌面原生模式（连接 `desktop-backend` 真实 Rust 核心与透明穿透悬浮窗）：

```sh
cd desktop-app
npm ci
npm run tauri dev
```

### 3. 自动打包 Windows `.exe`

推送到 `main`、`master` 或 `v*` 标签时，GitHub Actions 会先运行 Rust 核心测试，再在 Windows 上打包桌面客户端。也可以在 Actions 手动运行 **Build Windows Desktop App (.exe)**。

构建完成后，进入该次运行的 **Artifacts**，下载 `dow4-tactical-ping-windows`。压缩包包含可直接运行的 `dow4-ping-app.exe`、NSIS 安装程序和 MSI 安装包。
