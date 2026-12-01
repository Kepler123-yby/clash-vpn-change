# macOS 启动识别与本地安装

## 结论

macOS 上启动 Clash Verge Rev 并加载订阅后，可直接运行 `clash-vpn-change --region JP`。本轮交付当前订阅内的地区测速和选点，提供 Apple Silicon 本地安装包。

## 变更内容

- 自动读取 `~/Library/Application Support/io.github.clash-verge-rev.clash-verge-rev/clash-verge.yaml`，从中获取 Unix 套接字或本机 HTTP 控制地址。也可用 `--config` 指定控制器与策略组。
- `packaging/build-macos.sh` 根据本机架构构建，将版本与架构写入 DMG 文件名。磁盘映像包含 CLI、许可证及安装说明。
- 测试用模拟控制器覆盖 macOS 配置发现和选点，并显式设定已接受连接的阻塞模式，避免测试读取受监听套接字模式影响。

## 效果与验证方式

本地产物为 `dist/0.1.7/clash-vpn-change-0.1.7-macos-arm64.dmg`，大小 1,676,246 字节。

SHA-256 为 `5470cff1937342b9a84f9dfdfb96c5d9d7585091b2430ad339a571151c7caf41`。

在 macOS 26.6.2（arm64）上，格式检查、Clippy 和全部 24 个 Cargo 测试通过。从已挂载 DMG 安装的二进制显示 `clash-vpn-change 0.1.7`，并通过 16 个集成测试。本机 Clash Verge Rev 2.5.2 的 Unix 控制器返回 Mihomo `v1.19.29`，真实订阅只做了版本查询。

在仓库根目录运行以下命令验证并安装。

```sh
hdiutil verify dist/0.1.7/clash-vpn-change-0.1.7-macos-arm64.dmg
shasum -a 256 dist/0.1.7/clash-vpn-change-0.1.7-macos-arm64.dmg
open dist/0.1.7/clash-vpn-change-0.1.7-macos-arm64.dmg
mkdir -p "$HOME/.local/bin"
install -m 755 /Volumes/clash-vpn-change/clash-vpn-change "$HOME/.local/bin/clash-vpn-change"
"$HOME/.local/bin/clash-vpn-change" --version
"$HOME/.local/bin/clash-vpn-change" --region JP
```

升级前先停止旧进程，再从新版 DMG 重复安装。卸载时运行 `rm "$HOME/.local/bin/clash-vpn-change"`。

## 影响与风险

跨订阅自动轮换仍只支持 Linux 桌面托盘。启用 `--region JP` 后，若当前订阅没有可用日本节点，macOS 会报告本轮失败。当前 DMG 为 Apple Silicon 本地构建，未做 Apple 公证或 Intel Mac 验证。

## 回滚方式

代码可在 `codex-mac` 上用 `git revert` 撤销本次提交。已安装的 CLI 可从之前的安装包覆盖恢复，或用上述命令卸载。

## 待确认

GitHub Release 待明确发包指示。
