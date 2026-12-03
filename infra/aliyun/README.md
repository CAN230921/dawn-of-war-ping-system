# 杭州中转入口

`dow4-ping.canserve.top` 提供 HTTPS 出口归属检查。Nginx 按连接源地址匹配 APNIC 的大陆网段，`HEAD /v1/route` 返回 `X-DoW4-Country: CN` 或 `OTHER`。客户端对大陆出口选择杭州房间，其他出口选择 Cloudflare。两条线路维护独立房间。[APNIC IP 分配数据](https://ftp.apnic.net/stats/apnic/)

国内标点由杭州本机的 Rust 服务广播。它使用与 Worker 一致的标点消息和房间校验。将 `relay/native` 的构建结果安装到 `/opt/dow4-ping/dow4-aliyun-relay`，通过 `dow4-ping.service` 在回环地址 `127.0.0.1:18134` 运行。Nginx 把 `/v1/room` 转发到本机服务，站点模板保留 HTTP ACME 验证路径。

更新大陆网段表时，从 APNIC 下载 `delegated-apnic-latest`，先生成临时文件，再替换 `/etc/nginx/dow4-ping/cn-routes.conf` 并运行 `nginx -t`。通过后使用 `systemctl reload nginx` 平滑加载。杭州公网目前使用 IPv4，IPv6 网段已纳入生成器。

```sh
awk -f infra/aliyun/apnic-cn.awk delegated-apnic-latest > cn-routes.conf
```

杭州入口单独限制 96 条实时 WebSocket 会话。验证时用两个客户端连接杭州入口，用同一房间双向收发标点。回滚可将该入口切回 `X-DoW4-Relay: offline` 的 IP 检查配置，平滑重载 Nginx 后停用 `dow4-ping.service`。
