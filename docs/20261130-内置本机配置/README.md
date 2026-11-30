# 日常只传地区和时间间隔 · 0.1.2

## 结论

运行 `clash-vpn-change --region JP --interval 300` 即可立即选一次日本节点，并在每轮结束后等待五分钟。按 Ctrl+C 停止。

## 变更内容

CLI 内置控制接口 `/tmp/verge/verge-mihomo.sock`、策略组「节点选择」和同名代理集合。省略 `--config` 时直接使用这些值。省略 `--interval` 只执行一轮。内置配置下省略 `--region` 表示不限地区。显式传入 JSON 的原有命令继续使用该文件。

## 效果与验证方式

格式检查、Clippy 和 10 个测试通过，RPM 已通过本机摘要校验升级干跑。

用 `clash-vpn-change --version` 确认版本，再运行 `clash-vpn-change --region HK,JP`，在输出中查看节点和延迟。

Fedora x86_64 安装包为 `dist/0.1.2/clash-vpn-change-0.1.2-1.x86_64.rpm`（867,708 字节），SHA-256 为 `35f7d4bf82420e43e5221c92f582aff4b969ca6b4b791478d0029aa9981d3100`。下列命令从仓库根目录验证、安装或升级系统版。

```bash
pkg=dist/0.1.2/clash-vpn-change-0.1.2-1.x86_64.rpm
sha256sum "$pkg"
rpm -qpl "$pkg"
rpm --define '_pkgverify_level digest' -Uvh --test "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh "$pkg"
```

## 影响与风险

如果更换了控制接口或策略组名称，使用 `--config` 指向对应 JSON。已有多份订阅、自定义测速 URL 或节点地区映射的用户可继续使用原配置文件。

## 回滚方式

停止周期运行即可结束自动切换。系统版可用 `sudo rpm -e clash-vpn-change` 卸载；需要恢复旧版本时安装原 0.1.1 RPM。

## 待确认

无。
