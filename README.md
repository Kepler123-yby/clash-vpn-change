# vpn-change 使用指南

指定地区，让 Clash 或猫猫云自动测速并选节点。默认支持 Clash Verge Rev 和 Mihomo，Linux 上可用 `--client maomaoyun` 选择猫猫云。

## 日常使用

安装后，启动 Clash 并加载订阅，在任意目录运行以下命令即可选一次日本节点。首次运行也无需准备 JSON 或单独执行脚本。

```bash
vpn-change --region JP
```

要每五分钟重新选一次日本节点：

```bash
vpn-change --region JP --interval 300
```

多个地区用逗号隔开，例如 `--region HK,JP`。自动识别时，省略地区表示不限地区。

程序会立即执行第一轮，每轮结束后等待 300 秒。按 **Ctrl+C** 停止。要恢复先前的节点，可在 Clash 的策略组里选回输出中显示的原节点。

### 猫猫云 Linux

打开已登录并已连接的猫猫云 Linux 客户端，将窗口留在中文主页。在同一个桌面会话里运行命令。程序通过 Linux 无障碍服务读取节点列表，调用客户端的单节点测速，再核对切换后的当前节点。需要系统提供 `busctl` 和桌面 AT-SPI 服务。

```bash
vpn-change --client maomaoyun --region JP
vpn-change --client maomaoyun --region JP --interval 300
```

测速期间请让程序操作节点页。客户端完成节点测速后，程序会返回主页。如果客户端另有 Mihomo 外部控制器，可以通过 `--controller <本机控制地址>` 直接接入，或用 `--config <配置.json>` 固定策略组，配置中可加 `"node_multipliers": {"节点完整名称": 2.5}`。外部控制口能响应 `/version`，`7897` 是 SOCKS5 代理流量端口。

猫猫云只在当前订阅内选节点。先按地区筛选并测延迟，在 300 ms 内按倍率从高到低排序，同倍率时优先保留当前节点，否则选延迟最低的。同档当前节点要满足地区和测速要求。若所有可用节点都超过 300 ms，按延迟选，延迟相同再比倍率。倍率可从 `2x`、`x2.5`、`2×`、`2倍` 等节点名称标记读取。300 ms 内明确倍率优先于未知倍率。

### Clash 何时换节点

以 `--region JP` 为例，当前节点属于日本且本轮测速成功时，按下表决定是否切换。

| 当前节点 | 其他可用日本节点中的最低延迟 | 结果 |
| --- | --- | --- |
| 300 ms | 80 ms | 保留当前节点 |
| 301 ms | 300 ms | 切到 300 ms 的节点 |
| 410 ms | 410 ms | 保留当前节点 |

当前节点不符合地区要求或本轮测速确认失败时，选择本订阅内已测通的最快地区节点。当前节点的测速结果无法确认时，会输出原因并停止本轮。

### 当前订阅全挂时自动换订阅

在 Linux 的 Clash Verge Rev「订阅」页导入两份或更多订阅，让它们在托盘的「订阅」菜单中各有唯一名称。使用上面的地区命令即可启用故障切换，桌面会话需要能运行 `busctl --user`。

以 `--region JP` 为例，当前订阅只要有一个可用日本节点就继续使用。当前策略组没有日本候选，或所有日本候选均已测速并确认失败时，程序按托盘菜单顺序逐份尝试其他订阅。每次切换后会等待 Verge 完成重载，重新识别控制器和策略组，再用同一地区测速。首个成功的订阅会保持启用。全部失败时会尝试恢复最初的订阅和节点，并输出恢复结果。

- 单节点最多测 3 秒，一份订阅内的所有代理集合共用 10 秒，一轮内所有订阅累计最多测 30 秒。每个请求取这三项的剩余最小值。Verge 的重载、恢复和节点写入另计。
- 预算用尽仍有地区候选未测完时，保留本轮开始时的选择。密钥错误、策略组不可读或节点重名时，终端会报告原因。
- 已设置 `--interval` 时，启动阶段连接失败也会按间隔重试。自动模式每轮重新识别运行配置，可跟随你手动更换的订阅。
- 切换和回滚都给 Verge 托盘留出至少半秒的操作间隔。轮换会应用各订阅的路由规则；要固定配置，可用 `--config`。
- 按 Ctrl+C 中断后，再次运行原命令即可。程序立即核对未完成的切换，沿用上次操作剩余的 35 秒确认时间。确认原订阅和节点已恢复后，会自动清理记录。
- 看到「恢复待确认」时，按提示打开 Verge 托盘的「订阅」菜单，选定一份订阅。周期模式会在后续检查中识别新的选择。若已手动选中第三份订阅，程序会保留它。
- 独立 Mihomo 和无可用 Verge 托盘的环境仍可测当前配置内的节点。状态目录只读时，若能确认没有其他切换或待恢复记录，可继续选择当前订阅内的节点。跨订阅轮换需要可访问的桌面托盘和可写的用户状态目录。

## 首次安装和配置

### 1. 安装 CLI

**通用 Linux 版**提供 x86_64 和 ARM64 两种架构。先运行 `uname -m`，按结果下载对应压缩包：

| `uname -m` | 下载文件 |
| --- | --- |
| `x86_64` | `vpn-change-linux-x86_64.tar.gz` |
| `aarch64` 或 `arm64` | `vpn-change-linux-arm64.tar.gz` |

在下载目录解压，下例为 x86_64。ARM64 用户将第一行的文件名换成表中对应的名称。

```sh
tar -xzf vpn-change-linux-x86_64.tar.gz
./vpn-change --version
./vpn-change --region JP --interval 300
```

要在任意目录使用下文的短命令，可把程序装到个人目录。升级时停止正在运行的 CLI，解压新版后再次执行安装命令。

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 vpn-change "$HOME/.local/bin/vpn-change"
export PATH="$HOME/.local/bin:$PATH"
```

**RPM 版**供 x86_64 用户通过系统包管理器安装或升级。在安装包所在目录运行：

```sh
sudo rpm --define '_pkgverify_level digest' -Uvh ./vpn-change-0.1.9-1.x86_64.rpm
/usr/bin/vpn-change --version
```

两个版本都应显示 `vpn-change 0.1.9`。从 `clash-vpn-change` 升级后，将定时任务和脚本改用 `vpn-change`，仍可通过 `--config` 使用原 JSON 路径。策略组记忆和订阅恢复状态沿用原目录。旧的个人安装可从 `~/.local/bin` 移除。卸载个人安装用 `rm "$HOME/.local/bin/vpn-change"`，卸载 RPM 用 `sudo rpm -e vpn-change`。

### 2. 首次运行

运行 `vpn-change --region JP`。首行会列出控制器、策略组和代理集合。规则模式使用兜底规则指向的手动策略组，全局模式从 `GLOBAL` 开始检查当前选中的组。有多个可选组且无法判断时，在终端输入一次编号。以后同一控制器会复用仍有效的选择。后台使用前可以先在终端运行一次。

Linux 上会读取 Clash Verge Rev 的运行配置或 Mihomo、Clash 常用配置目录里的 `config.yaml`，支持 XDG 目录。程序会验证控制接口返回的版本。常见的 `7897` 是代理流量端口，只有运行配置里的控制端口或套接字才能用于切换。

### 3. 可选配置

使用非标准配置目录、多个本机实例，或想固定策略组时，用 `--config` 指定 JSON。这会跳过启动识别。已有配置可继续使用。

```bash
mkdir -p ~/.config/vpn-change
vi ~/.config/vpn-change/config.json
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

如果 `controller` 填的是上例中的 `.sock` 路径，可以直接跳到「使用手动配置运行」。自动识别 HTTP 控制器时，CLI 可读取同一份运行配置里的普通单行密钥。使用手动 JSON、复杂 YAML 写法或收到 HTTP 401 时，可通过环境变量提供密钥。[Mihomo 外部控制配置](https://wiki.metacubex.one/config/general/)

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

**让 CLI 读取密钥。** 自动识别模式会先使用环境变量指定的值，未设置时读取运行配置。使用手动 JSON 时，将 `controller` 设为实际 HTTP 地址，并通过环境变量提供密钥。在准备运行 CLI 的 Bash 终端执行以下命令，按提示粘贴同一把密钥并回车（输入时不会回显）。新开终端时重复这一步。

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

### 4. 使用手动配置运行

```bash
vpn-change --config ~/.config/vpn-change/config.json
```

一次成功切换的输出示例：

```text
从 "日本-优化2" 切到 "日本-优化3"（订阅 "节点选择"，132 ms，延迟最低）
订阅 "节点选择"：匹配 5，尝试 5，可用 2，耗时 3002 ms，请求超时 × 3
```

每个匹配节点都要通过本轮测速，即使只有一个候选。终端会说明保留当前节点的原因，例如「处于 300 ms 保留范围内」。若全部测速失败，程序会保留当前选择并列出原因。

## 更改地区和测速设置

命令行里的 `--region` 只对本次运行生效。要长期使用某个地区组合，编辑配置中的 `regions`。

```bash
# 香港和日本的节点都参与本轮测速
vpn-change --region HK,JP

# 本次比较所有地区
vpn-change --region ''
```

以下字段可按需加到同一份 JSON 配置中。修改配置后，重新启动正在周期运行的 CLI。

| 可选字段 | 默认值 | 何时调整 |
| --- | --- | --- |
| `node_regions` | `{}` | 节点名称难以识别时直接指定地区，例如 `"node_regions": {"线路 01": "JP"}`。键须与 Clash 中的节点全名一致。 |
| `test_url` | `https://www.gstatic.com/generate_204` | 要按另一个目标网站的延迟选节点时，填写所有候选都应能访问、接受 HEAD 请求并返回 HTTP 2xx 的地址。 |
| `node_timeout_ms` | `3000` | 可缩短至 1–3000 毫秒，旧配置中更大的合法值按 3000 毫秒执行。 |
| `round_timeout_ms` | `30000` | 可缩短至 2000–30000 毫秒，旧配置中更大的合法值按 30000 毫秒执行。每份订阅仍最多测 10 秒。 |
| `concurrency` | `8` | 同时进行的测速数，可填 1–64。 |

## 地区命令速查

安装 0.1.9 后，在任意目录运行下表中的命令。每轮结束后等待 300 秒。只想运行一次时，省略 `--interval 300`。

| 地区 | `--region` 代码 | 每 5 分钟选一次 |
| --- | --- | --- |
| 日本 | `JP` | `vpn-change --region JP --interval 300` |
| 香港 | `HK` | `vpn-change --region HK --interval 300` |
| 台湾 | `TW` | `vpn-change --region TW --interval 300` |
| 新加坡 | `SG` | `vpn-change --region SG --interval 300` |
| 韩国 | `KR` | `vpn-change --region KR --interval 300` |
| 美国 | `US` | `vpn-change --region US --interval 300` |
| 英国 | `GB` | `vpn-change --region GB --interval 300` |
| 德国 | `DE` | `vpn-change --region DE --interval 300` |
| 法国 | `FR` | `vpn-change --region FR --interval 300` |
| 荷兰 | `NL` | `vpn-change --region NL --interval 300` |
| 加拿大 | `CA` | `vpn-change --region CA --interval 300` |
| 澳大利亚 | `AU` | `vpn-change --region AU --interval 300` |
| 中国大陆 | `CN` | `vpn-change --region CN --interval 300` |
| 香港和日本 | `HK,JP` | `vpn-change --region HK,JP --interval 300` |
| 不限地区 | 空字符串 | `vpn-change --region '' --interval 300` |

地区参数接受两个英文字母，大小写均可，多选用英文逗号连接。英国用 `GB`，美国用 `US`；程序会把节点名中的 UK、USA 分别识别为这两个地区。其他地区也可以传两字母代码，例如瑞士用 `CH`。节点名含独立代码或对应国旗即可匹配，也可以用配置中的 `node_regions` 指定节点所属地区。能否选到节点取决于当前订阅。

## 遇到报错

| 终端提示 | 怎么处理 |
| --- | --- |
| 未找到可用的 Mihomo 控制器 | 启动 Clash 并检查外部控制接口。若配置在自定义路径，使用 `--config` 指定实际地址。 |
| 没有含可测速节点的 select 策略组 | 加载订阅，并确认有可手动选择具体节点的策略组。 |
| 请选择策略组 | 在终端运行一次并输入编号，或用 `--config` 固定策略组。 |
| 无法读取目标策略组，尝试 0 | 先确认 Clash 已启动，再核对 `controller`。Linux 上使用示例套接字时，可运行 `curl --unix-socket /tmp/verge/verge-mihomo.sock http://localhost/version`。返回版本信息表示接口可用。 |
| HTTP 401 | 在运行 CLI 的终端重新设置 `MIHOMO_SECRET`。 |
| HTTP 404 或目标策略组必须是 select 类型 | 读取策略组时报错，检查 `group` 的全名和类型；读取某份订阅时报错，检查对应的 `providers` 名称。 |
| 无匹配节点 | 核对地区代码和代理集合。若目标节点名称没有地区标识，在 `node_regions` 中补上对应关系。 |
| 无可用节点 | 查看每份订阅列出的原因。超时可在 Clash 中测试同一 URL；重名节点需在订阅中加前缀区分；提示「节点不在目标策略组」时检查策略组成员。 |

更多命令选项可运行 `vpn-change --help`。
