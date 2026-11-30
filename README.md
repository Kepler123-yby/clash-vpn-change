# clash-vpn-change 使用指南

指定地区，让 Clash 自动测延迟并切到最快的可用节点。运行前请先启动 Clash Verge Rev 或 Mihomo，并加载你平时使用的订阅。

## 日常使用

从 0.1.2 开始，CLI 内置本机 Clash Verge Rev 的控制套接字 `/tmp/verge/verge-mihomo.sock`，策略组和代理集合均为「节点选择」。在任意目录传入地区即可测速并切换一次：

```bash
clash-vpn-change --region JP
```

要每五分钟重新选一次日本节点：

```bash
clash-vpn-change --region JP --interval 300
```

多个地区用逗号隔开，例如 `--region HK,JP`。使用内置配置时，省略地区表示不限地区。

程序会立即执行第一轮，每轮结束后等待 300 秒。按 **Ctrl+C** 停止。要恢复先前的节点，可在 Clash 的策略组里选回输出中显示的原节点。

## 首次安装和配置

### 1. 安装 CLI

在 Fedora x86_64 上，进入 RPM 所在目录，执行以下命令安装或升级。仓库中的安装包位于 `dist/0.1.2/`。

```bash
sudo rpm --define '_pkgverify_level digest' -Uvh ./clash-vpn-change-0.1.2-1.x86_64.rpm
/usr/bin/clash-vpn-change --version
```

版本应显示 `clash-vpn-change 0.1.2`。本地 RPM 使用摘要校验。下文使用命令名 `clash-vpn-change`；如果终端找到的是旧版，运行 `type -a clash-vpn-change` 查看路径，改用已安装的 0.1.2 完整路径。

### 2. 可选：自定义配置

日常使用内置配置可直接运行上面的命令。需要使用其他控制器、策略组或代理集合时，创建以下文件，并在运行时用 `--config` 指定它。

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

#### HTTP 控制器：生成并写入密钥

如果 `controller` 填的是上例中的 `.sock` 路径，可以直接跳到「运行并查看结果」。使用 HTTP 地址时，按下列步骤让 Mihomo 和 CLI 使用同一把密钥。[Mihomo 外部控制配置](https://wiki.metacubex.one/config/general/)

**生成密钥。** 如果控制器已经设置过密钥，直接沿用，跳到「让 CLI 读取密钥」。首次设置时，在终端运行下面的命令，复制输出的完整一行（64 个十六进制字符）：

```bash
openssl rand -hex 32
```

**写入控制器。** 按你启动 Mihomo 的方式选择一种：

- **Clash Verge Rev**：打开「设置 → Clash 设置 → 外部控制」，启用外部控制，把监听地址填为 `127.0.0.1:9097`，把刚生成的值粘贴到访问密钥栏，保存并应用设置。[Clash Verge Rev 外部控制设置](https://www.clashverge.dev/faq/other.html)
- **独立运行 Mihomo**：编辑启动时加载的 `config.yaml`，在顶层填写下面两项。已有同名字段时直接修改原值。把引号中的占位文字替换为刚生成的密钥，保存后重启 Mihomo。

```yaml
external-controller: 127.0.0.1:9097
secret: "在此粘贴生成的完整密钥"
```

**让 CLI 读取密钥。** 在 CLI 的 `config.json` 中将 `controller` 设为 `"http://127.0.0.1:9097"`。密钥通过环境变量传入。在准备运行 CLI 的 Bash 终端执行以下命令，按提示粘贴同一把密钥并回车（输入时不会回显）。新开终端时重复这一步。

```bash
read -rsp 'Mihomo 控制器密钥：' MIHOMO_SECRET
echo
export MIHOMO_SECRET
```

**验证连接。** 在同一个终端运行：

```bash
printf 'Authorization: Bearer %s\n' "$MIHOMO_SECRET" |
  curl --noproxy '*' -sS -i -H @- http://127.0.0.1:9097/version
```

返回 `200 OK` 和版本信息后即可运行 CLI。返回 `401 Unauthorized` 时，核对控制器已保存的密钥并重新输入。若提示连接被拒绝，检查外部控制是否已启用，以及命令中的端口是否与监听地址一致。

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
clash-vpn-change --region HK,JP

# 本次比较所有地区
clash-vpn-change --region ''
```

以下字段可按需加到同一份 JSON 配置中。修改配置后，重新启动正在周期运行的 CLI。

| 可选字段 | 默认值 | 何时调整 |
| --- | --- | --- |
| `node_regions` | `{}` | 节点名称难以识别时直接指定地区，例如 `"node_regions": {"线路 01": "JP"}`。键须与 Clash 中的节点全名一致。 |
| `test_url` | `https://www.gstatic.com/generate_204` | 要按另一个目标网站的延迟选节点时，填写所有候选都应能访问、接受 HEAD 请求并返回 HTTP 2xx 的地址。 |
| `node_timeout_ms` | `3000` | 单节点测速等待时间，可填 1–32767 毫秒。 |
| `round_timeout_ms` | `30000` | 整轮时间上限，可填 2000–600000 毫秒。节点多且出现「尚未测速」时可调大。 |
| `concurrency` | `8` | 同时进行的测速数，可填 1–64。 |

## 地区命令速查

在项目根目录运行下表中的命令，每轮结束后等待 300 秒。只想测速切换一次，就删掉 `--interval 300`。已安装 0.1.2 的用户可以把 `./target/release/clash-vpn-change` 换成 `clash-vpn-change`。

| 地区 | `--region` 代码 | 每 5 分钟选一次 |
| --- | --- | --- |
| 日本 | `JP` | `./target/release/clash-vpn-change --region JP --interval 300` |
| 香港 | `HK` | `./target/release/clash-vpn-change --region HK --interval 300` |
| 台湾 | `TW` | `./target/release/clash-vpn-change --region TW --interval 300` |
| 新加坡 | `SG` | `./target/release/clash-vpn-change --region SG --interval 300` |
| 韩国 | `KR` | `./target/release/clash-vpn-change --region KR --interval 300` |
| 美国 | `US` | `./target/release/clash-vpn-change --region US --interval 300` |
| 英国 | `GB` | `./target/release/clash-vpn-change --region GB --interval 300` |
| 德国 | `DE` | `./target/release/clash-vpn-change --region DE --interval 300` |
| 法国 | `FR` | `./target/release/clash-vpn-change --region FR --interval 300` |
| 荷兰 | `NL` | `./target/release/clash-vpn-change --region NL --interval 300` |
| 加拿大 | `CA` | `./target/release/clash-vpn-change --region CA --interval 300` |
| 澳大利亚 | `AU` | `./target/release/clash-vpn-change --region AU --interval 300` |
| 中国大陆 | `CN` | `./target/release/clash-vpn-change --region CN --interval 300` |
| 香港和日本 | `HK,JP` | `./target/release/clash-vpn-change --region HK,JP --interval 300` |
| 不限地区 | 空字符串 | `./target/release/clash-vpn-change --region '' --interval 300` |

地区参数接受两个英文字母，大小写均可，多选用英文逗号连接。英国用 `GB`，美国用 `US`；程序会把节点名中的 UK、USA 分别识别为这两个地区。其他地区也可以传两字母代码，例如瑞士用 `CH`。节点名含独立代码或对应国旗即可匹配，也可以用配置中的 `node_regions` 指定节点所属地区。能否选到节点取决于当前订阅。

## 遇到报错

| 终端提示 | 怎么处理 |
| --- | --- |
| 无法读取目标策略组，尝试 0 | 先确认 Clash 已启动，再核对 `controller`。Linux 上使用示例套接字时，可运行 `curl --unix-socket /tmp/verge/verge-mihomo.sock http://localhost/version`。返回版本信息表示接口可用。 |
| HTTP 401 | 在运行 CLI 的终端重新设置 `MIHOMO_SECRET`。 |
| HTTP 404 或目标策略组必须是 select 类型 | 读取策略组时报错，检查 `group` 的全名和类型；读取某份订阅时报错，检查对应的 `providers` 名称。 |
| 无匹配节点 | 核对地区代码和代理集合。若目标节点名称没有地区标识，在 `node_regions` 中补上对应关系。 |
| 无可用节点 | 查看每份订阅列出的原因。超时可在 Clash 中测试同一 URL；重名节点需在订阅中加前缀区分；提示「节点不在目标策略组」时检查策略组成员。 |

更多命令选项可运行 `clash-vpn-change --help`。
