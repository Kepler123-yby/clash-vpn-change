# clash-vpn-change

在一个 Clash/Mihomo 实例中比较多份订阅的代理节点。每轮先按地区筛选，再用 Mihomo 重新测速，最后把目标策略组切到该轮成功测速中延迟最低的节点。只剩一个候选时也会测速。

## 配置与运行

1. 将 `controller` 填为 Mihomo 的本机 HTTP 控制地址，或 `external-controller-unix` 的绝对路径。Clash Verge Rev 用户可直接填写 `/tmp/verge/verge-mihomo.sock`。如果 HTTP 控制端设有 `secret`，运行工具时通过环境变量 `MIHOMO_SECRET` 提供。
2. 让实际承接流量的 `select` 策略组通过 `use` 直接引用所有参与比较的 `proxy-provider`。节点名称须在订阅及策略组的其他成员中全局唯一，订阅之间可用 Mihomo 的 `override.additional-prefix` 区分同名节点。含字面 `%xx`（如 `%20`）的名称需要先重命名，以免 Mihomo 将它解码成其他节点名。
3. 安装 RPM 后，复制示例配置并填写 controller、策略组名称和订阅名称。配置里的订阅顺序用于延迟相同时取舍。

```bash
cp /usr/share/doc/clash-vpn-change/config.example.json ./clash-vpn-change.json
clash-vpn-change --config ./clash-vpn-change.json --region HK,JP
clash-vpn-change --config ./clash-vpn-change.json --region JP --interval 300
```

`--region` 覆盖配置里的 `regions`，多个地区取并集，传 `--region ''` 可清除限制。地区从 `node_regions` 的精确节点名映射、节点名中的地区代码、国旗和常见别名识别。开启地区限定时，地区缺失或识别冲突的节点会被排除。可用 `node_regions` 为这些节点指定地区，例如 `{"Tokyo relay A": "JP"}`。

默认每节点最多测速 3 秒，每轮最多 30 秒，最多并行 8 个测速请求。所有订阅使用同一测试 URL，HTTP 2xx 计为测速成功。延迟相同先比较配置中的订阅顺序，同一订阅内取先返回的结果。某份订阅读取失败或全部节点测速失败时，其他订阅仍参与比较。达到测速时限后只比较已成功返回的结果。没有可用结果时保留当前代理，打印每份订阅的尝试次数、失败原因和耗时。单轮执行失败返回非零状态，周期运行继续下一轮。

目标节点已经生效时会输出当前节点和延迟。需要切换时，工具写入策略组并读回确认。要恢复原选择，可以停止周期运行，然后在 Clash 中选回日志里的原节点。

## 发布与开发

Fedora / RHEL 系的交付格式为 `.rpm`，产物在 `dist/<version>/`。安装后的命令为 `/usr/bin/clash-vpn-change`，示例配置可在 `/usr/share/doc/clash-vpn-change/` 找到。Mihomo 控制端需要独立运行。macOS 的 `.dmg` 需在 macOS 上构建和验证。

Rust 采用 edition 2021。提交前检查 `cargo fmt`、`cargo clippy --all-targets -- -D warnings` 和 `cargo test`。
