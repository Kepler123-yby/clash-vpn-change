# AGENTS.md - 本项目库的工作约定

本仓库约束 AI 在本项目中的行为。**铁律**：

1. 先判模式，再动手；判不准就问一句，不要猜。
2. 任何模式都允许只读操作：读文件、grep/find、ls、git status/log/diff。test 模式的额外权限是新建 `scratch_*` 临时文件并跑新用例。
3. 改文件仅限 code / test 模式；plan 默认零落盘，写方案文档需先问用户。
4. code 模式**产生行为 / 产物变化**时必须落 `docs/`（见「交付文档」）；无效果变化时可不写，但要在回复里说明为何不写。

## 模式判定

| 模式 | 触发（语义优先，示例非穷举） | 改文件 | 结束必须交付 |
| --- | --- | --- | --- |
| **code** | 「完成…」「现在我需要…功能」「当前实现和我的要求有问题」「帮我改…」 | ✅ 限于本次需求涉及的文件，且**只在 `codex-mac` 分支** | 改了什么 / 为什么 / 影响文件 / 如何回滚 + **按格式在 codex-mac 上提交一次** |
| **plan** | 「规划…」「方案」「怎么实现…」「设计一下…」「先想想怎么做」 | ❌ 不动代码（写 `plan.md` 须先问用户） | brainstorming 式多方案对比 → 推荐方案 → 等用户敲定后转 code |
| **review** | 「验证…」「debug…」「看看为什么…」「这样对不对」「评估…」「评审…」 | ❌ 只读 | 现状 → 问题 → 建议改法 → **改前 vs 改后差异**，等批准 |
| **test** | 「测试…」「跑一下…」 | ✅ 仅临时测试文件 | 用例 / 结果 / 结论；用户敲定后删除 |

**另：任何模式的交付物都需要是可直接安装运行的程序包（Linux 通用 `.tar.gz`，另保留 `.rpm` / macOS `.dmg`），详见「交付形态」。**

**未命中任何模式** → 只做信息性回答，不改文件，先问是否需要改。

## code 模式约束

- 最小改动；不顺手重构、不顺手改格式、不动无关文件。
- 跨文件大改先出方案，得到「可以」再动手。
- 不擅自加依赖、改构建配置、改 LICENSE。
- **纯文档 / 规则类改动仍走 code 模式**，提交类型用 `docs`，同样适用本节其余约束。
- **先切分支**：开工前确保在 `codex-mac` 分支（不存在则 `git switch -c codex-mac`），禁止直接在 `main` 上改代码。
- **收尾必提交**：每次执行完 code（一次需求 = 一次提交）立即 commit 一次，提交规则见下节。
- 禁止 rebase / reset / commit --amend / force push；push 仅限分支策略允许的 `codex-mac:mac` 与 `v<version>-mac` tag，其它 push 需明确要求。
- **不合并到 main**：mac 上所有工作都留在 `codex-mac`，每次交付推远程 `mac` 分支，**用户只判断是否发布安装包**，其余细节由 agent 抉择，详见下节分支策略。

## 提交规范（仅 code 模式）

- **时点**：一次需求改完、自检通过后**立即提交一次**；中途不拆碎提交，一次需求只留一个 commit。
- **范围**：只提交本次 code **生成的改动**。
  - 必须显式点名：`git add <file1> <file2> ...`
  - 禁用 `git add -A` / `git add .` / `git commit -a`，避免带入 AGENTS.md、README 之外的手改、临时文件、无关改动。
  - 不提交：`scratch_*` / `tests/tmp/` 临时测试文件、`.env` 密钥凭据、构建产物。
  - 例外：**同一 docs 主题文件夹的追加修改**（`docs/<主题>/` 内已有文件）视为本次生成内容，允许一起提交。
- **格式**：`<type>：<简述>`（**全角冒号**，中文简述，一句话说清做了什么）

  | type | 用途 |
  | --- | --- |
  | `update` | 功能迭代 / 行为调整 / 文案与配置更新 |
  | `fix` | 修 bug |
  | `feat` | 新增能力 |
  | `refactor` | 只改结构不改行为 |
  | `test` | 测试相关 |
  | `docs` | 纯文档 / 规则改动（仍走 code 模式） |
  | `chore` | 杂项（依赖、脚本、格式） |

  示例：
  ```
  update：智能选择支持地区限定硬过滤
  fix：地区限定内无可用节点时误回退全量
  ```
- 可选正文：空一行后写动机、影响文件、验证方式；需要时补 `Refs:`。
- 提交前先 `git status --short` + `git diff` 自查，确保暂存区只有本次生成的内容；有越界改动则撤回。

## 交付文档（docs）

每次交付给用户的效果必须写成文档，**用户不应靠阅读代码了解效果**。

- **位置**：`docs/<YYYYMMDD>-<主题>/README.md`，一个主题一个文件夹，文件夹名直接体现本次汇报主题（如 `docs/20261130-地区限定/README.md`）；需要多篇时同文件夹内加 `design.md` / `usage.md` 等。
- **格式**：必须 Markdown；中文，结论先行，一屏可读。不堆代码，需要定位时只给 `文件:行`。
- **固定小节**：结论 → 变更内容 → 效果与验证方式（用户自己怎么验证）→ 影响与风险 → 回滚方式 → 待确认。
- **是否写、写多少由 agent 根据自身进度自行决定**：产生行为 / 产物变化必写；纯探索、无效果变化可不写，但回复里要说明为何不写。同一主题多次迭代写进同一文件夹（追加小节，不另开新文件夹）。
- **提交**：docs 与对应 code 同一提交（同一 `git add` 名单，格式 `<type>：<简述>`）；回复用户时**给出文档路径**，不能只说“已改”。
- 不把 docs 当垃圾桶：临时试验数据、日志、报文仍归 `scratch_*` / `tests/tmp/`，不算交付物。

## 交付形态（可下载安装包）

交付物必须是**用户能直接下载安装并运行**的软件，不是“源码自己编译”，也不是“跑一个脚本”。

- **按当前系统决定目标**（开工前先 `uname -s` 确认）：
  - Linux → 默认交付 **x86_64 和 ARM64 两个静态 musl `.tar.gz`**，解压后可直接运行。保留 x86_64 **`.rpm`** 供 RPM 用户安装。
  - macOS → **`.dmg`**
  - 其他系统 → 先问用户，不自行选格式。
- **产物统一放** `dist/<version>/`（已 .gitignore，不进仓库）；包名 `clash-vpn-change`，版本与 `Cargo.toml` 一致。
- **Linux 通用包**：使用 `packaging/build-linux.sh` 构建。归档根目录包含可执行文件和 LICENSE，发布前验证两个架构，并在交付文档标明实测的发行版和模拟环境。
- **RPM**：用 `rpmbuild`（系统自带）或 `cargo-generate-rpm`；静态编译（musl 可选）或声明 `Requires`。安装后二进制到 `/usr/bin/clash-vpn-change`。自验：`rpm -qpl <rpm>` 列表合理 + `sudo rpm -ivh --test <rpm>` 干跑通过。
- **DMG**：`hdiutil` 仅 macOS 可用，**必须在 macOS 上打**；Linux 机器上不得伪造 dmg，只能交构建脚本并明确标注“未在 macOS 验证”。dmg 内为 `.app` 或裸二进制 + 安装说明。
- **每次交付的 docs 必须写**：产物文件名、大小、`sha256sum`、安装命令、升级/卸载命令、自验命令。
- 构建产物、`target/` 不提交；`dist/` 默认被 `.gitignore` 忽略，用户明确要求入库时用 `git add -f` 并在 docs 说明。
- **版本单一真源**：`Cargo.toml` 的 version；rpm / dmg 产物名必须与之一致，每版在 `docs/<日期>-<主题>/` 写变更摘要。发包时是否需要 bump 版本号、bump 到多少**由 agent 自行抉择**（用户只定是否发包）。
- **交付出口 = 远程 `mac` 分支（每次）+ 用户认定发包时的 assets**：产物不进仓库、不靠合 main 交付；每次提交即推 `codex-mac:mac`，仅当用户明确要发包才在 `v<version>-mac` tag 的 GitHub Release assets 带安装包（详见「分支策略」发包方式）；发包时在 docs 列出 asset 清单与 `sha256sum`。
- 不擅自安装工具链（如 `rustup`）或打包依赖：**先报告缺什么、给命令，等用户点头**。

## 分支策略（mac：`codex-mac` 长期分支，不并 main）

- **mac 上全部操作只在 `codex-mac` 分支**：改代码、提交都只在它上面；`main` 保持可发布、干净，禁止直接提交、手改、合并。
- **本地 → 远程映射固定**：本地 `codex-mac` 发布为远程分支 **`mac`**（`git push origin codex-mac:mac`）；远程 `codex` 属另一台 Linux 机器，本机不产生、不修改。
- 流程：`git switch codex-mac`（不存在则 `git switch -c codex-mac`）→ 改 → 自检（fmt / clippy / test）→ 提交 → 先报档位 → **推 `origin mac`（每次都推）** → 用户认定要发包时：review → test → 用户点头 → **打 tag `v<version>-mac` + 发 assets**。
- **绝不合并到 main**：`codex-mac` → `main` 的合并一律不做；用户说「合并」时先确认是否其实指「发布」，未明确点名 `main` 则按发布处理。
- **两档交付：推分支 vs 发包**：
  - **推分支（每次都做）**：每次需求提交后立即 `git push origin codex-mac:mac`（非 force）。小改动、纯文档、规则调整做到这一档即交付完成，不打 tag、不发包。
  - **推之前先报**：每次交付前先报一句「本次按小改动处理：只推 `codex-mac:mac`，不发包」，**报完立即执行**，不等确认（推 / 报的细节由 agent 自行抉择）；只在用户当场纠正时才改档。
  - **发包（唯一由用户判断的点）**：**用户只判断「是否发布安装包」**，其余执行细节（版本号是否 bump、bump 到多少、tag / asset 命名、发布说明内容）均由 agent 自行抉择，不逐项问。没收到「这版要发包」「发包吧」「出包」之类的指示，一律只推分支。用户认定要发包时，须同时满足三条：
    1. **review 通过**：走 `open-code-review` 技能，无阻塞级 findings；遗留建议已告知用户。
    2. **tests 通过**：test 模式实际跑通的用例与结果已报告，无失败用例。
    3. **用户明确点头**：出现「可以发」「发布吧」「出包」之类的显式同意。默许、沉默、只说“看着行”都不算。
- 未满足任一条 → 只推分支、**停在 codex-mac**，不得打 tag、不得发包，不得为了让 tests 绿而改测试集。
- **回环**：发包阶段 review 出现 critical / high → 回 code 模式在 `codex-mac` 修 → 重跑 test → 重新 review，直到无阻塞级 findings 才可请求发包。
- **发包方式**：`dist/<version>/` 自验通过 → 在 `codex-mac` 上打**带平台后缀的 tag `v<Cargo.toml version>-mac`** → `gh release create v<version>-mac dist/<version>/*`，发布说明取自对应 `docs/<日期>-<主题>/README.md`。

  发包同样不通过合并 main 交付；mac 的成果至少必须落到远程 `mac` 分支，只在本地提交不算交付。
- 推送：常规动作是推 `codex-mac:mac` 与该 tag（`git push origin v<version>-mac`），一律非 force；**不推 `main`**，不碰 `origin/codex`。
- 远程 `origin/codex` 属**另一台 Linux 机器**的工作分支：**保留、不删除、不重命名、不 force push**；本机只用 `codex-mac`。
- 本规则生效前已落在 `main` 上的提交**视为历史、不追溯**；要收口（迁移到 codex-mac）必须用户明确授权 `git reset --hard`，AI 不得自行修改 main 历史。
- 禁止：在 main 上改代码、把 `codex-mac` 合进 main、force push、reset main 历史。

## plan 模式约束

- 先 brainstorming：发散 ≥2 个可行方案，禁止一上来就给单一路线。应使用 `brainstorming` skill 驱动发散，需要落地计划时用 `writing-plans`。
- 每个方案写清：思路、改动点、依赖/成本、风险、可回滚性。
- 结尾给推荐方案 + 不推荐方案被否的理由，并列出待用户决策的选择项。
- 只有用户明确敲定（「就这个」「按方案 A」）后才转 code 模式动手，未敲定前一行代码都不改。
- 方案被否 → 回到 brainstorming，不擅自折中或偷偷推进。
- 默认零落盘：方案写在回复里；只有用户同意后才落成 `docs/<日期>-<主题>/plan.md`。

## review 模式约束

- **不得修改仓库文件**；工具自身缓存、日志、临时 diff 不算落盘。跑测试也必须是现有用例。
- **按文件类型分派审查方式**：
  - 源码文件（`*.rs`、`*.toml`、脚本等 OCR 支持的类型）→ **必须**走 open-code-review 技能。
  - 纯 `.md` / 规则 / 规格文件 → OCR 会以 `unsupported_ext` 排除，允许宿主直接逐行审，但**必须在报告里声明降级原因并列出覆盖清单**（`ocr delegate preview` 的 total / reviewable / excluded）。
- open-code-review 选择：有独立 LLM provider 用原生模式，无则用委派模式（delegate），一律先抽简短业务上下文经 `--background` 传入。
- 输出必须是**行级 findings**（文件:行 → 问题 → 建议）；技能建议“顺手修”时仍不改文件，只写入建议。
- 输出必须含 before / after 差异，否则视为未完成。
- 不动手，等用户批准后再切 code 模式。

## test 模式约束

- 临时文件集中放（`tests/tmp/` 或 `/tmp`），命名前缀 `scratch_`。
- 测完报告：用例、结果、结论；确认后才删。

## Rust 约定

- 项目为 cargo 工程，edition 2021；源码在 `src/`，测试在 `tests/` + `#[cfg(test)]`。
- **自检三道关**（code 模式算完成的最低线）：`cargo fmt` → `cargo clippy --all-targets -- -D warnings` → `cargo test`，全绿才提交。
- 错误处理：库/内部用 `thiserror` 或自定义 enum，二进制入口允许 `anyhow`；**不用 `unwrap()`/`expect()` 处理可预期错误**，不靠 `panic!` 做流程控制。
- 禁用 `unsafe`，除非讲明必要性并获准。
- 新增第三方 crate（如 HTTP 客户端、异步运行时、序列化）必须**先报名字与理由**再引入，不静默加依赖。
- 命名/模块遵循 rustfmt 与 clippy 默认风格，不手动对齐、不写无关格式化 diff。

## 技能选用（每个模式都要先做）

技能目录（按顺序探测，取第一个存在的）：`$CODEX_HOME/skills` → `~/.codex/skills` → 仓库内 `.agents/skills`；均不存在则跳过技能流程并说明。

流程：接到任务 → 先看下表有没有匹配技能 → 有则先读 `SKILL.md` 再按其步骤执行 → 无则按 AGENTS.md 通用规则。

| 场景 | 首选技能 |
| --- | --- |
| review / 代码审查 | `open-code-review`（有独立 provider）或 `open-code-review-delegate`（复用宿主模型） |
| plan / 方案发散 | `brainstorming`，落地计划用 `writing-plans`，执行计划用 `executing-plans` |
| review 中的 debug | `systematic-debugging`、`diagnosing-superpowers` |
| test | `test-driven-development`、`verification-before-completion` |
| 大规模并行改动 | `subagent-driven-development`、`dispatching-parallel-agents` |
| 收尾 / 分支处理 | `requesting-code-review`、`receiving-code-review`、`finishing-a-development-branch`、`using-git-worktrees` |

**优先级：本文件的模式约束 > 技能建议。** 例如 review 模式下技能说“已顺手修好”，也一律不准改文件，只给建议。

## 项目速览（AI 必读）

- 目标：按本轮测速选节点，当前地区节点不超过 300 ms 时保留，超过 300 ms 且有更低延迟时切换，当前节点失效或地区不符则选可用地区节点；支持**地区限定**（硬过滤，先筛地区再测速选优）；同一运行配置内的多个代理集合合并选优。Linux Verge 的独立订阅配置按当前订阅优先，地区候选确认耗尽才切换，全部失败则恢复原订阅和节点并报告尝试链。
- 语言：**Rust**（edition 2021，cargo 工程）。
- 现状：仅有 README / LICENSE / AGENTS.md / docs，实现未开始；动手前先确认入口与依赖。
- 待补：目录结构、运行与发布方式 —— 由用户确认后填入，禁止 AI 臆造。

## 汇报格式（每次结束）

1. 模式：code / review / test / plan
2. 做了什么
3. 影响文件
4. 交付文档路径（含“本次未写，原因：…”）
5. 待确认点 / 下一步

消息里只写以上摘要；详细内容以 `docs/` 为准，不在回复里重复展开。
