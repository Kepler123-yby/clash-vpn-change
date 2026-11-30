# 0.1.3 启动时识别 Clash 环境

## 结论

启动 Clash 并加载订阅后，运行 `clash-vpn-change --region JP --interval 300` 即可每五分钟重新选择日本节点。省略间隔只执行一轮。

## 变更内容

Bash 检查脚本已编入 CLI。程序从本机运行配置取得控制地址，以版本接口确认可用性，再根据模式、默认路由和组成员确定策略组及代理集合。首行会显示识别结果。如果需要人工选择，终端会列出编号，并按控制地址记住选择。显式传入 `--config` 时直接使用原 JSON。

## 效果与验证方式

Fedora x86_64 安装包为 `clash-vpn-change-0.1.3-1.x86_64.rpm`，934,707 字节，SHA-256 为 `d142dfc30b0b84c427387c929c990f83ec1668dd8334c937910816a503e39d91`。在安装包所在目录运行下列命令。安装和升级使用同一条 `-Uvh` 命令。

```bash
pkg=./clash-vpn-change-0.1.3-1.x86_64.rpm
sha256sum "$pkg"
rpm -qpl "$pkg"
rpm --define '_pkgverify_level digest' -Uvh --test "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh "$pkg"
/usr/bin/clash-vpn-change --version
/usr/bin/clash-vpn-change --region JP
```

已通过格式检查、Clippy 和 11 项 Rust 测试。用本机控制器的只读快照识别出「节点选择」及其同名代理集合；模拟控制器验证了跨订阅切换、HTTP 密钥、歧义提示、记忆选择、全局嵌套组和空订阅。已校验包内文件、运行包内二进制，并完成系统升级干跑及独立数据库副本上的首次安装干跑。

本机终端优先使用的用户级命令已升级，运行 `clash-vpn-change --version` 显示 0.1.3。系统包仍是原版本。

## 影响与风险

同时运行多个实例时，程序优先使用标准路径中首个通过验证的控制器。使用非标准路径或要固定其他实例时，请传 `--config`。策略组选择保存在 `${XDG_STATE_HOME:-$HOME/.local/state}/clash-vpn-change/`。切换订阅或运行模式后请重新启动 CLI 以重新识别。

## 回滚方式

按 Ctrl+C 停止周期切换，在 Clash 中选回所需节点。卸载系统包用 `sudo rpm -e clash-vpn-change`，恢复上版用 `sudo rpm --define '_pkgverify_level digest' -Uvh --oldpackage ./clash-vpn-change-0.1.2-1.x86_64.rpm`。

本机用户级命令可用 `cp ~/.local/bin/clash-vpn-change.0.1.1 ~/.local/bin/clash-vpn-change` 恢复到升级前的版本。

## 待确认

无。
