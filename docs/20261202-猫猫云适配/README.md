# vpn-change 0.1.8 猫猫云 Linux 适配

## 结论

项目、命令和安装包改名为 `vpn-change`。猫猫云 6.0.0 只在当前订阅内选点。地区匹配且延迟不超过 300 ms 的节点先比倍率，再比延迟。如果当前节点已在最高倍率档且不超过 300 ms，则保留。所有可用节点都超过 300 ms 时，优先选延迟最低的。

## 变更内容

- 新增 `--client maomaoyun`。它在已连接的中文客户端主页打开节点页，遍历列表，只触发指定地区的单节点测速，最后在主页核对当前节点。同名节点或关键测速结果无法确认时，保留当前节点。
- 测速使用客户端报告的延迟，倍率从节点名称读取。`7897` 已确认是 SOCKS5 流量端口。此版本客户端通过 Linux 桌面无障碍服务接入，所以需要 `busctl`、AT-SPI 和运行中的猫猫云窗口。
- Clash 仍是默认模式。旧 JSON 可继续用 `--config` 指定。Clash 的策略组记忆和订阅恢复状态沿用此前的目录。

## 效果与验证方式

打开已连接的猫猫云并回到主页，确认终端与客户端在同一桌面会话，然后运行：

```sh
vpn-change --client maomaoyun --region JP
vpn-change --client maomaoyun --region JP --interval 300
```

Fedora 45 x86_64 的猫猫云 6.0.0 实测从 `0.5×` 日本节点切到 `1× / 67 ms` 的日本节点，并通过主页读回核验。无匹配地区时保留原节点。最终 RPM 解包复测时，客户端未能确认关键候选的延迟值已刷新，程序保留了当前节点。

格式化、Clippy 和 50 项测试通过。通用包在 Fedora 45 x86_64 原生环境和 QEMU 11.1.3 ARM64 用户态模拟环境执行了版本检查与 4 项猫猫云测试。RPM 的文件清单、解包后二进制以及临时数据库中的安装和升级干跑均通过。系统级干跑需要 `sudo` 认证，临时数据库干跑跳过了磁盘空间检查。

安装包在 `dist/0.1.8/`。在安装包目录运行 `sha256sum vpn-change*` 核对摘要。

| 文件 | 字节数 | SHA-256 |
| --- | ---: | --- |
| `vpn-change-linux-x86_64.tar.gz` | 1295499 | `0e0b3dbfdbd32ca3fed55b2195e4f4b5b29654de87e1ff86db17ee1be04e980f` |
| `vpn-change-linux-arm64.tar.gz` | 1213162 | `2d5f13b84b9fd6bb85de2a5e3ebf8f7e050e1c7f7649026e94d258b76b31bb39` |
| `vpn-change-0.1.8-1.x86_64.rpm` | 1025630 | `d98a0a20b1b2bd36099919e3d81cf3718348a395bae5700571972fc3b7eecbfa` |

下例使用 x86_64，ARM64 将压缩包名换成 `vpn-change-linux-arm64.tar.gz`。

```sh
tar -xzf vpn-change-linux-x86_64.tar.gz
./vpn-change --version
install -Dm755 vpn-change "$HOME/.local/bin/vpn-change"
```

个人版升级时停止旧程序，重复安装命令并更新定时任务中的命令名。卸载使用 `rm "$HOME/.local/bin/vpn-change"`。

```sh
pkg=./vpn-change-0.1.8-1.x86_64.rpm
rpm -qpl "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh --test "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh "$pkg"
/usr/bin/vpn-change --version
```

RPM 安装和升级使用同一条 `-Uvh` 命令，升级会替换旧 RPM。卸载使用 `sudo rpm -e vpn-change`。

## 影响与风险

桌面模式会滚动节点列表，候选跨页或需要复测时，一轮可能耗时几十秒。按 Ctrl+C 中断后，如果节点页仍开着，先切回主页再开始下一轮。客户端更新后，节点页的无障碍控件结构可能变化。

## 回滚方式

停止周期命令并在客户端选回原节点。个人版可卸载 `vpn-change` 并重新安装 `clash-vpn-change` 0.1.7。RPM 可卸载 `vpn-change` 后重新安装原版 RPM。源码回滚使用 `git revert <本次提交>`。

## 待确认

后续可用日常地区和定时间隔观察长期运行效果。

## 0.1.9 修复猫猫云测速等待

### 结论

猫猫云两次测速得到相同的毫秒数时也能正常结束。`vpn-change --client maomaoyun --region JP` 已在 Fedora 45 x86_64 的猫猫云 6.0.0 实测完成，分两批处理了 20 个候选，保留了 `0.5× / 122 ms` 的当前节点。

### 变更内容

测速时跟踪延迟控件消失和重新出现的过程。程序按批次显示进度，出结果便继续，每批等待有上限。再次执行时会先关闭上轮中断留下的节点页，再开始测速。

### 效果与验证方式

格式化、Clippy 和 52 项测试通过。回归用例覆盖延迟相同但控件已经重建，以及测速前后的超时文本相同。x86_64 原生和 QEMU 11.1.3 ARM64 验证了版本和猫猫云用例。RPM 的文件清单、解包版本以及临时数据库中的安装和从 0.1.8 升级干跑均通过。系统级干跑需要 `sudo` 认证。

| 文件 | 字节数 | SHA-256 |
| --- | ---: | --- |
| `vpn-change-linux-x86_64.tar.gz` | 1295980 | `0ecc8139df473e87ef549eab37ad88d05424056ea6a090e3d0cbe64c3bbdf7f5` |
| `vpn-change-linux-arm64.tar.gz` | 1213501 | `6e47e400799a3cb647250ef42cd24811b8c4aff5c1c991cd0850f72cee93913d` |
| `vpn-change-0.1.9-1.x86_64.rpm` | 1026263 | `42801abc235c3ecbd738429fce0b2e67dbc5570240a0756b18339b045f98f01a` |

从 `dist/0.1.9/` 安装或升级。通用包下例使用 x86_64，ARM64 用户替换第一行中的架构。运行 `sha256sum vpn-change*` 核对上表摘要。

```sh
tar -xzf vpn-change-linux-x86_64.tar.gz
install -Dm755 vpn-change "$HOME/.local/bin/vpn-change"
"$HOME/.local/bin/vpn-change" --version
```

```sh
pkg=./vpn-change-0.1.9-1.x86_64.rpm
rpm -qpl "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh --test "$pkg"
sudo rpm --define '_pkgverify_level digest' -Uvh "$pkg"
/usr/bin/vpn-change --version
```

版本应为 `0.1.9`。打开并连接猫猫云后，运行 `vpn-change --client maomaoyun --region JP`，命令末尾无需续行符 `\`。个人版卸载用 `rm "$HOME/.local/bin/vpn-change"`，RPM 卸载用 `sudo rpm -e vpn-change`。

### 影响与风险

等待到期仍有候选未出结果时，本轮明确报告超时并保留当前节点。测速中手动改变节点列表也可能使本轮提前结束。

### 回滚方式

个人版用 0.1.8 通用包覆盖当前可执行文件。RPM 在 0.1.8 安装包目录运行 `sudo rpm --define '_pkgverify_level digest' -Uvh --oldpackage ./vpn-change-0.1.8-1.x86_64.rpm`。

### 待确认

可在常用地区和周期运行场景中继续观察客户端响应。
