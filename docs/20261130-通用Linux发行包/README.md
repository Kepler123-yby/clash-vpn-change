# 0.1.4 通用 Linux 发行包

## 结论

根据 `uname -m` 选择 x86_64 或 ARM64 压缩包，解压即可使用。CLI 自行查找本机 Mihomo 控制器。Fedora 等使用 RPM 的系统也可安装 x86_64 RPM。

## 变更内容

启动探测移入 Rust。通用包使用 musl 静态链接，执行程序无需 Bash 或系统 glibc。两个压缩包均在根目录提供有执行权限的 CLI 和 LICENSE。构建入口为 `packaging/build-linux.sh`，版本取自 Cargo.toml。

## 效果与验证方式

发布目录为 `dist/0.1.4/`。可使用 `sha256sum 文件名` 核对所下载的包。

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `clash-vpn-change-linux-x86_64.tar.gz` | 1,066,662 | `bde47c105edff407dd27244347bba2017a91fa242bf5c0407d1bdf33827409bc` |
| `clash-vpn-change-linux-arm64.tar.gz` | 1,007,974 | `2c639e3928b5d94914f13d3ec4f3734ebc7e482db45473bee9a7085da7b48bbf` |
| `clash-vpn-change-0.1.4-1.x86_64.rpm` | 876,569 | `3f537dcec2051b7343e1d0392011f58d4d249ecc49f35cc102eb24f6c9f87489` |

在下载目录执行。ARM64 用户将首行换为对应的压缩包名。安装与升级使用同一条 `install` 命令。

```sh
tar -xzf clash-vpn-change-linux-x86_64.tar.gz
./clash-vpn-change --version
mkdir -p "$HOME/.local/bin"
install -m 755 clash-vpn-change "$HOME/.local/bin/clash-vpn-change"
"$HOME/.local/bin/clash-vpn-change" --region JP --interval 300
```

RPM 安装或升级用 `sudo rpm --define '_pkgverify_level digest' -Uvh ./clash-vpn-change-0.1.4-1.x86_64.rpm`。可用 `rpm -qpl ./clash-vpn-change-0.1.4-1.x86_64.rpm` 检查安装路径，再运行 `/usr/bin/clash-vpn-change --version` 检查版本。

格式、Clippy 和 13 项 Rust 测试通过。x86_64 发布包在 Fedora 45 主机及 Debian 13、Ubuntu 24.04.5、Arch Linux、Alpine 3.22 容器中各通过 10 项集成测试，涵盖自动识别、单节点测速和跨订阅切换。ARM64 发布包通过 QEMU 运行同一组用例。RPM 通过新装与升级干跑，解包后的程序也通过 10 项集成测试。

## 影响与风险

发行版容器共用 Fedora 主机内核。ARM64 使用用户态模拟验证，尚未在物理 ARM64 机器上测试。测速和切换验收均连接模拟控制器。

## 回滚方式

按 Ctrl+C 停止周期运行，重新安装保留的上一版二进制即可回滚。本机个人安装已升级到 0.1.4，运行 `cp ~/.local/bin/clash-vpn-change.0.1.3 ~/.local/bin/clash-vpn-change` 可恢复原版。卸载个人安装用 `rm "$HOME/.local/bin/clash-vpn-change"`。RPM 可卸载（`sudo rpm -e clash-vpn-change`）或降级（`sudo rpm --define '_pkgverify_level digest' -Uvh --oldpackage ./clash-vpn-change-0.1.3-1.x86_64.rpm`）。

## 待确认

无。
