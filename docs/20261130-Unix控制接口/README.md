# Clash Verge Rev 本地控制接口 · 0.1.1

## 结论

CLI 可以直接连接 Clash Verge Rev 的 Unix 控制接口。将 JSON 的 `controller` 设置成实际的套接字绝对路径，本机为 `/tmp/verge/verge-mihomo.sock`。

## 变更内容

新增 Unix 套接字传输，原有本机 HTTP 地址继续可用。本机用户版已放入 `~/.local/bin/clash-vpn-change`，地区和策略组分别设置为 `JP` 和「节点选择」。

## 效果与验证方式

运行一次，或在第二条命令中每轮结束后等待五分钟。周期运行时按 Ctrl+C 停止。

```bash
~/.local/bin/clash-vpn-change --config ~/.config/clash-vpn-change/config.json
~/.local/bin/clash-vpn-change --config ~/.config/clash-vpn-change/config.json --interval 300
```

9 个回归用例通过。实机测速 5 个节点，2 个可用，切到「日本-优化3」后通过控制接口读回确认。

RPM 位于 `dist/0.1.1/clash-vpn-change-0.1.1-1.x86_64.rpm`，大小为 867,794 字节。SHA-256 为 `847bc95b9a0c908ce2b485c50ec3ec25ea69aef812695448e66bea7dac16c197`。以下命令可从仓库根目录核验并安装或升级系统版。

```bash
pkg=dist/0.1.1/clash-vpn-change-0.1.1-1.x86_64.rpm
sha256sum "$pkg"
rpm -qpl "$pkg"
rpm --define '_pkgverify_level digest' -Uvh --test "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh "$pkg"
```

## 影响与风险

本机系统版仍为 0.1.0。上述用户版命令使用绝对路径，可从任意目录运行。套接字路径随客户端设置而定。本地 RPM 使用摘要校验，已通过升级干跑。

## 回滚方式

停止周期运行，按需在 Clash Verge 中选回先前节点。删除 `~/.local/bin/clash-vpn-change` 即可撤销用户版安装。系统版可用 `sudo rpm -e clash-vpn-change` 卸载。

## 待确认

无。

## 使用指南更新

[使用指南](../../README.md) 提供 0.1.1 的安装、个人配置、单次和周期运行命令，并按终端提示列出排错步骤。已有用户可以直接从首节运行。本次只更新文档，沿用上述 RPM 和校验值。

使用 HTTP 控制器时，可按指南生成密钥，在 Clash Verge Rev 或独立 Mihomo 中保存，再用 `MIHOMO_SECRET` 验证连接。使用 Unix 套接字的用户可跳过密钥配置。
