# 交付形态改为系统安装包（rpm / dmg）

> 主题：交付物定义。本文是交付说明，你不需要读代码或构建脚本。

## 结论

以后交给你的是**能直接下载安装运行的安装包**，不是源码、不是脚本。按运行系统决定格式：Linux → `.rpm`，macOS → `.dmg`，其他系统先问。

## 当前机器探测结果（Fedora 45）

| 项 | 状态 |
| --- | --- |
| `rpmbuild` | ✅ 已装 `/usr/bin/rpmbuild` |
| `rpm` | ✅ 已装 |
| `cargo` / `rustc` | ❌ **未安装** |
| `cargo-generate-rpm` | ❌ 未安装 |
| `hdiutil` | ❌ 不存在（macOS 专属，正常） |

结论：本机可以出 rpm（工具齐全），但**出包前必须先装 Rust 工具链**；dmg 只能在 macOS 上构建，本机无法产出。

## 变更内容

| 文件 | 改了什么 |
| --- | --- |
| `AGENTS.md` | 新增「交付形态（可下载安装包）」：系统判定、产物目录、rpm/dmg 各自的自验方式、docs 必写字段、禁止擅自装工具链；模式判定表后加一句总要求 |
| `README.md` | 新增「发布形态」表（系统 → 产物 → 打包工具）与产物命名规则 |
| `.gitignore` | 新建：忽略 `/target`、`/dist`、`scratch_*`、`.env` |

关键约束：

- 产物放 `dist/<version>/`，**不进 git**；包名 `clash-vpn-change`，版本跟随 `Cargo.toml`。
- rpm 自验：`rpm -qpl` 文件清单合理 + `sudo rpm -ivh --test` 干跑通过。
- dmg 必须在 macOS 打包，Linux 上**不得伪造**，只能交脚本并标注“未在 macOS 验证”。
- 每次交付的 docs 必写：产物名、大小、`sha256sum`、安装命令、升级/卸载命令、自验命令。
- 不擅自安装工具链或打包依赖——先报告缺什么、给命令，等你点头。

## 效果与验证方式

1. 检查规则：`git show HEAD --stat` 应包含 `AGENTS.md`、`README.md`、`.gitignore`。
2. 检查产物隔离：安装包会落在 `dist/`，`git status` 应保持干净（已被忽略）。
3. 将来验收安装包时按 docs 里的命令自己跑：`sha256sum`、`rpm -qpl`、`sudo rpm -ivh --test`、`clash-vpn-change --version`。

## 影响与风险

- 交付链条变长：Rust 编译 + 打包 + 校验，每轮交付耗时高于源码交付。
- 本机缺 Rust 工具链，这是当前唯一硬阻塞；macOS 侧无法在本机验证，dmg 质量依赖你的机器实测。
- 静态链接与否会影响“换机器能否跑”，需要尽早定（musl 静态 vs glibc 动态 + `Requires`）。

## 回滚方式

- `git revert <本次提交>` 即恢复为源码交付口径。
- 删产物：`rm -rf dist/`。

## 待确认

1. 是否现在安装 Rust 工具链（`sudo dnf install cargo rust` 或 rustup）？装完我才可能产出 rpm。
2. 链接策略：**musl 静态**（单文件、跨发行版、体积大）还是 **glibc 动态 + Requires**（体积小、依赖系统库）？
3. rpm 是否走 `rpmbuild` 手写 spec，还是用 `cargo-generate-rpm` 自动生成（需额外装 crate）？
