# Mihomo 按地区自动切换 0.1.0

## 结论

在同一 Mihomo 实例里，根据本轮测速自动切换到指定地区内最快的可用节点。支持比较多份订阅，只有一个匹配节点时也会先测速。

## 变更内容

- `--region HK,JP` 先筛香港和日本，再对合格节点统一测速。`--interval 300` 可每轮完成后等待 300 秒再执行。
- 默认最多并发 8 次测速，每节点 3 秒、每轮 30 秒。订阅异常时继续比较已发现的其他节点。全失败时保留当前代理，并打印每份订阅的尝试记录。
- Fedora 45 x86_64 交付 `clash-vpn-change-0.1.0-1.x86_64.rpm`（867,806 字节），位于 `dist/0.1.0/`。SHA-256 为 `2f663d18fc97595f4ad0a5eac56cc03725f264d2eb5237ed3f9ab3964b5d92d8`。

## 效果与验证方式

在仓库根目录中核对摘要和文件清单后安装。此本地包未签名，`_pkgverify_level digest` 只为当前 RPM 命令指定摘要校验。

```bash
pkg=dist/0.1.0/clash-vpn-change-0.1.0-1.x86_64.rpm
sha256sum "$pkg"
rpm -qpl "$pkg"
rpm --define '_pkgverify_level digest' -ivh --test "$pkg"
sudo rpm --define '_pkgverify_level digest' -ivh "$pkg"
clash-vpn-change --version
```

按[项目说明](../../README.md)填写安装包里的示例配置，执行 `clash-vpn-change --config ./clash-vpn-change.json --region JP`，对照日志和 Mihomo 中的当前节点。`cargo fmt`、Clippy 和 8 个测试均通过。RPM 通过本机摘要校验安装干跑，包内二进制在隔离的 Mihomo 1.19.26 实例中完成切换，并验证了流量实际走向获胜节点。

## 影响与风险

目标组须承接你的代理规则，并通过 `use` 直接引用配置的订阅。Mihomo 按名称切换，节点名称须全局唯一。地区无法识别时可在 `node_regions` 中指定。测速达到本轮时限时，以已成功确认的样本为准。

## 回滚方式

停止周期运行后，在 Mihomo 中选回日志里的原节点。升级时把 `pkg` 改为新版本路径，再执行 `sudo rpm --define '_pkgverify_level digest' -Uvh "$pkg"`。卸载执行 `sudo rpm -e clash-vpn-change`。代码回滚可用 `git revert` 撤销本次 `feat` 提交。

## 待确认

安装后用你的实际订阅验证目标策略组、节点命名和地区识别。

## 地区命令速查

[使用指南的地区对照表](../../README.md#地区命令速查)列出 0.1.2 的常用地区代码、多地区和不限地区的写法。安装 RPM 后，可在任意目录直接复制表中的命令运行。
