# clash-vpn-change 使用指南

指定地区，让 Clash 自动测延迟并切到最快的可用节点。运行前请先启动 Clash Verge Rev 或 Mihomo，并加载你平时使用的订阅。

## 已有配置，直接运行

如果已装好 0.1.1 用户版，并已将配置保存到 `~/.config/clash-vpn-change/config.json`，在任意目录运行下面这条命令即可测速并切换一次：

```bash
~/.local/bin/clash-vpn-change --config ~/.config/clash-vpn-change/config.json
```

要每五分钟重新选一次日本节点：

```bash
~/.local/bin/clash-vpn-change --config ~/.config/clash-vpn-change/config.json --region JP --interval 300
```

程序会立即执行第一轮，每轮结束后等待 300 秒。按 **Ctrl+C** 停止。要恢复先前的节点，可在 Clash 的策略组里选回输出中显示的原节点。

## 首次安装和配置

### 1. 安装 CLI

在 Fedora x86_64 上，进入 RPM 所在目录，执行以下命令安装或升级。仓库中的安装包位于 `dist/0.1.1/`。

```bash
sudo rpm --define '_pkgverify_level digest' -Uvh ./clash-vpn-change-0.1.1-1.x86_64.rpm
/usr/bin/clash-vpn-change --version
```

版本应显示 `clash-vpn-change 0.1.1`。本地 RPM 使用摘要校验。下文使用命令名 `clash-vpn-change`；如果终端找到的是旧版，运行 `type -a clash-vpn-change` 查看路径，改用已安装的 0.1.1 完整路径。

### 2. 创建自己的配置文件

用编辑器打开以下文件。已有配置的用户可以直接编辑原文件。

```bash
mkdir -p ~/.config/clash-vpn-change
vi ~/.config/clash-vpn-change/config.json
```

以下是 Linux 上 Clash Verge Rev 的配置示例。它使用「节点选择」策略组，只测日本节点。

```json
{
  "controller": "/tmp/verge/verge-mihomo.sock",
  "group": "节点选择",
  "providers": ["节点选择"],
  "regions": ["JP"]
}
```

| 字段 | 怎么填 |
| --- | --- |
| `controller` | 填 Mihomo 运行配置中 `external-controller-unix` 的绝对路径。使用 HTTP 控制器时，把已启用的 `external-controller` 地址写成带 `http://` 的形式，例如 `http://127.0.0.1:9097`。流量代理端口 `mixed-port`（例如 `7897`）另有用途。 |
| `group` | 填你平时手动切换节点的策略组全名。这个组须为 `select` 类型，并被你的代理规则使用。 |
| `providers` | 填给这个组提供节点的代理集合名称。上例中集合也叫「节点选择」。若策略组通过 `use` 引用了两份订阅，可填 `["订阅A", "订阅B"]`，名称换成配置里的实际值。 |
| `regions` | 填两位地区代码，如 `["JP"]` 或 `["HK", "JP"]`。填 `[]` 或省略该字段即可比较所有地区。 |

使用套接字时，可以直接列出本机代理集合的名称，供填写 `providers` 时核对：

```bash
curl -fsS --unix-socket /tmp/verge/verge-mihomo.sock http://localhost/providers/proxies |
  python3 -c 'import json,sys; print(*json.load(sys.stdin)["providers"], sep="\n")'
```

如果使用 HTTP 控制器且设置了 `secret`，在**运行 CLI 的同一个 Bash 终端**输入密钥：

```bash
read -rsp 'Mihomo 控制器密钥：' MIHOMO_SECRET
echo
export MIHOMO_SECRET
```

### 3. 运行并查看结果

```bash
clash-vpn-change --config ~/.config/clash-vpn-change/config.json
```

一次成功切换的输出示例：

```text
从 "日本-优化2" 切到 "日本-优化3"（订阅 "节点选择"，132 ms，延迟最低）
订阅 "节点选择"：匹配 5，尝试 5，可用 2，耗时 3002 ms，请求超时 × 3
```

每个匹配节点都要通过本轮测速，即使只有一个候选。看到「保留当前节点」表示当前节点已是本轮最优。若全部测速失败，程序会保留当前选择并列出原因。

## 更改地区和测速设置

命令行里的 `--region` 只对本次运行生效。要长期使用某个地区组合，编辑配置中的 `regions`。

```bash
# 香港和日本一起测速，选两地中最快的节点
clash-vpn-change --config ~/.config/clash-vpn-change/config.json --region HK,JP

# 本次比较所有地区
clash-vpn-change --config ~/.config/clash-vpn-change/config.json --region ''
```

以下字段可按需加到同一份 JSON 配置中。修改配置后，重新启动正在周期运行的 CLI。

| 可选字段 | 默认值 | 何时调整 |
| --- | --- | --- |
| `node_regions` | `{}` | 节点名称难以识别时直接指定地区，例如 `"node_regions": {"线路 01": "JP"}`。键须与 Clash 中的节点全名一致。 |
| `test_url` | `https://www.gstatic.com/generate_204` | 要按另一个目标网站的延迟选节点时，填写所有候选都应能访问、接受 HEAD 请求并返回 HTTP 2xx 的地址。 |
| `node_timeout_ms` | `3000` | 单节点测速等待时间，可填 1–32767 毫秒。 |
| `round_timeout_ms` | `30000` | 整轮时间上限，可填 2000–600000 毫秒。节点多且出现「尚未测速」时可调大。 |
| `concurrency` | `8` | 同时进行的测速数，可填 1–64。 |

## 遇到报错

| 终端提示 | 怎么处理 |
| --- | --- |
| 无法读取目标策略组，尝试 0 | 先确认 Clash 已启动，再核对 `controller`。Linux 上使用示例套接字时，可运行 `curl --unix-socket /tmp/verge/verge-mihomo.sock http://localhost/version`。返回版本信息表示接口可用。 |
| HTTP 401 | 在运行 CLI 的终端重新设置 `MIHOMO_SECRET`。 |
| HTTP 404 或目标策略组必须是 select 类型 | 读取策略组时报错，检查 `group` 的全名和类型；读取某份订阅时报错，检查对应的 `providers` 名称。 |
| 无匹配节点 | 核对地区代码和代理集合。若目标节点名称没有地区标识，在 `node_regions` 中补上对应关系。 |
| 无可用节点 | 查看每份订阅列出的原因。超时可在 Clash 中测试同一 URL；重名节点需在订阅中加前缀区分；提示「节点不在目标策略组」时检查策略组成员。 |

更多命令选项可运行 `clash-vpn-change --help`。
