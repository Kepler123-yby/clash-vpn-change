# AI 协作规则体系（效果说明）

> 主题：本仓库 AI 工作约定的当前形态。本文是交付说明，规则正文在 `AGENTS.md`，你**不需要读它**也能验收。

## 结论

AI 在本仓库的行为已被约束成四模式（code / plan / review / test）+ 三条合并门槛 + 强制交付文档。规则从 6 行扩到覆盖判定、技能、提交、分支、文档五块。

## 变更内容

| 项 | 结果 |
| --- | --- |
| 模式判定 | code / plan / review / test 四模式，语义优先；未命中任何模式 → 只答不改，先问 |
| plan | 必须先发散 ≥2 方案（用 `brainstorming` 技能），写明思路/成本/风险/可回滚性，**你敲定后**才动手 |
| review | 只读；必须走 `open-code-review` 技能（有 provider 用原生，无则 delegate 模式），输出行级 findings + 改前改后差异 |
| test | 只允许临时测试文件，前缀 `scratch_`，报告后经你点头才删 |
| 提交 | 一次需求一次提交，`<type>：<简述>`（update / fix / feat / refactor / test / docs / chore），只 add 本次生成的文件 |
| 分支 | 代码只在 `codex-mac` 分支（2026-12-01 起改名，原 `codex`）；main 保持干净 |
| 文档 | 每次交付写 `docs/<日期>-<主题>/README.md`，本文即首例 |

## 效果与验证方式（你可自行验证）

1. 模式是否生效：下次对我说「验证一下这个改动」 → 应进入 review 且不修改任何文件。
2. 提交格式：`git log --oneline -5` → 每条形如 `update：xxx`（全角冒号）。
3. 分支隔离：`git branch -vv` → 新代码提交只出现在 `codex-mac`，`main` 不动。
4. 合并门槛：让 AI 在 review/test 未过时要求合并 → 应拒绝并说明缺哪一条。
5. 文档交付：`ls docs/` → 按主题分文件夹；`git show --stat <commit>` → docs 与代码在同一提交。

## 影响与风险

- 多一次 docs 写入与一次 commit，单次交付的耗时略增，换取“不读代码即可验收”。
- 规则依赖我自觉判定模式；若你只给一句模糊指令（如「优化一下」），可能被判为未命中模式而反问，这是设计意图。
- docs 与 code 同提交意味着文档改动也会进 code 提交范围，若你想让 docs 单独成 `docs：` 提交需另行说明。

## 回滚方式

- 单条规则：`git revert <commit>` 或直接编辑 `AGENTS.md` 对应小节。
- 整套规则回到初始：`git checkout 6c211c3 -- AGENTS.md`（初始版仅 6 行表格）。
- 删除本文档：`git rm -r docs/20261130-协作规则`

## 待确认

1. docs 文件夹命名用 `20261130-地区限定` 这种「日期-中文主题」是否合适？（也可改成英文 slug，如 `20261130-region-filter`）
2. 是否需要我补一份 `docs/` 索引（`docs/README.md` 列出所有主题），方便你翻历史交付？

---

## 追加：工作分支改名为 `codex-mac`（2026-12-01）

### 结论

`AGENTS.md` 里所有「在 `codex` 分支上做的事」已统一改为 `codex-mac`：切分支、写代码、提交、推送、合并、回环修复全部以 `codex-mac` 为准。当前仓库已在 `codex-mac` 分支上工作。

### 变更内容

| 位置 | 改前 | 改后 |
| --- | --- | --- |
| 模式判定表 code 行 | 只在 `codex` 分支 / 在 `codex` 上提交 | 只在 `codex-mac` 分支 / 在 `codex-mac` 上提交 |
| code 模式「先切分支」 | `git switch -c codex` | `git switch -c codex-mac` |
| 分支策略标题 | `分支策略（codex → main）` | `分支策略（codex-mac → main）` |
| 分支策略正文 | 只在 `codex` 分支写代码 / `git switch codex` | 只在 `codex-mac` 分支写代码 / `git switch codex-mac` |
| 合并门槛未满足 | 停在 `codex` | 停在 `codex-mac` |
| 回环 | 回到 `codex` 修 | 回到 `codex-mac` 修 |
| 合并命令 | `git merge --no-ff codex` | `git merge --no-ff codex-mac` |
| 推送 | 只推 `codex` | 只推 `codex-mac` |
| 历史收口 | 迁移到 `codex` 需授权 | 迁移到 `codex-mac` 需授权 |

**未改**：`AGENTS.md` 中技能目录探测行（`$CODEX_HOME/skills` → `~/.codex/skills`）指的是 Codex 工具的技能路径，与分支无关，保持原样。

### 效果与验证方式

1. `grep -n "codex" AGENTS.md` → 只剩第 141 行技能路径一句；其余分支相关全部为 `codex-mac`。
2. `git branch` → 当前分支为 `codex-mac`（远程仍存在 `origin/codex`，未做重命名推送）。
3. 下次让我改代码：我应先确认在 `codex-mac` 上，提交也只落在该分支。

### 影响与风险

- 纯规则 / 文案改动，**无代码、无构建产物**（不产出 tar.gz / rpm / dmg）。
- 远程 `origin/codex` 仍存在，且**属另一台 Linux 机器的分支，约定保留不删**；本地 `codex` 已不存在。两台机器各用自己的分支（Linux → `codex`，本机 → `codex-mac`），合并均走 `main`。
- `AGENTS.md` 已补一条硬约束：不得删除 / 重命名 / force push `origin/codex`。
- 合并命令已改为 `git merge --no-ff codex-mac`，旧命令会因分支不存在而失败。

### 回滚方式

- `git revert <本次提交>`，或把 `AGENTS.md` 中 `codex-mac` 手工改回 `codex`。
- 仅恢复分支名：`git switch codex-mac && git branch -m codex`（本地重命名，不动远程）。

### 待确认

1. 远程分支策略已定（2026-12-01 用户确认）：`origin/codex` 为另一台 Linux 机器的工作分支，**不删、不改**；本机只推 `codex-mac`。已写入 `AGENTS.md`，无需再确认。
2. 是否要求文档正文（如本文件标题里的「codex」字样）也一并清除？本次只改分支指向，历史叙述保留原名。
3. 两台机器的提交最终都合到 `main`，若出现分歧（两边都改了同一文件）由谁先合、需不需要我先做一次 `main` 同步？

---

## 追加：mac 上不并 main，最终以 Release assets 交付（2026-12-01）

### 结论

mac 这台机器的全部工作只留在 `codex-mac` 分支，**不做任何 codex-mac → main 的合并**。验收通过后的最终交付出口是**打 tag + 把安装包上传成 GitHub Release assets**，`main` 保持干净、不再作为发布通道。

### 变更内容

| 位置 | 改前 | 改后 |
| --- | --- | --- |
| 分支策略标题 | `分支策略（codex-mac → main）` | `分支策略（mac：codex-mac 长期分支，不并 main）` |
| 工作流程 | 改 → 自检 → 提交 → review → test → 用户点头 → **合并** | … → 用户点头 → **发布 assets** |
| 新增硬约束 | — | **绝不合并到 main**；用户说「合并」时先确认是否其实指「发布」 |
| 门槛命名与措辞 | 合并门槛 / 「可以合」「合并吧」 | 发布门槛 / 「可以发」「发布吧」「出包」 |
| 未过门槛 | 停在 codex-mac，不得合并 | 停在 codex-mac，**不得发布** |
| 回环终点 | … 请求合并 | … **请求发布** |
| 交付动作 | `git switch main && git merge --no-ff codex-mac` | 打 tag `v<version>` → `gh release create v<version> dist/<version>/*` |
| 推送 | 只推 codex-mac，main 合并且获要求才推 | 只推 `codex-mac` 与该版本 tag；**不推 main** |
| 禁止项 | 在 main 改代码 / force push / reset main | 再加一条：**把 codex-mac 合进 main** |
| 交付形态章节 | — | 新增「交付出口 = Release assets」：产物不进仓库、不靠合 main 交付，docs 列 asset 清单与 `sha256sum` |

### 效果与验证方式

1. `sed -n '90,104p' AGENTS.md` → 分支策略为「不并 main + 发布 assets」版本，已无 `git merge --no-ff` 字样。
2. `grep -n "合并" AGENTS.md` → 只剩「不合并 / 绝不合并 / 不得把 codex-mac 合进 main」这类**禁止**语义。
3. `git branch` → 本机仅 `codex-mac`；`main` 不动，`origin/codex`（Linux 机器）保留。
4. 下次我做完改动只会停在 `codex-mac` 等你点头；你说「发布吧」我才打 tag 上传 assets，你说「合并」我会先问是不是指发布。

### 影响与风险

- 纯规则 / 文案改动，**无代码、无构建产物**；本次不打 tag、不发布 assets、不 push。
- 发布方式改用 `gh` CLI + tag：若本机未登录 `gh` 或没有仓库权限，发布会卡在鉴权，届时按「先报告缺什么、等点头」处理，不擅自安装。
- `main` 从此不再接收 mac 的改动，长期会与 `codex-mac` 分叉；这是用户明确要求的形态，非缺陷。
- Linux 机器的 `origin/codex` 分支流程不受本规则约束（仍按它自己的约定走）。

### 回滚方式

- `git revert <本次提交>`。
- 仅恢复合并流程：把分支策略段落改回 `codex-mac → main` 并在文末补回 `git merge --no-ff codex-mac` 一行。
- 误发 assets：`gh release delete v<version> --yes`（tag 一并删除需加 `--cleanup-tag`），仓库文件不受影响。

### 待确认

1. 发布说明用「docs 里的 README 全文」还是我另写一段简短 release notes？（默认取该版本 docs 的结论段）
2. tag 用 `v<version>`（如 `v0.1.0`）还是带平台后缀（如 `v0.1.0-mac`），因为 Linux 机器可能也发同名版本？
3. Release 是建在 `main` 的提交上还是 `codex-mac` 的提交上？（默认建在 `codex-mac` 的 tag 上，这样 main 完全不动）

---

## 追加：mac 的成果必须发布到远程 `codex-mac` 分支（2026-12-01）

### 结论

mac 上的最终交付 = **把 `codex-mac` 推到远端 `origin/codex-mac`** + **在该 tag 的 GitHub Release 上传安装包 assets**。两段缺一不算发布；仍然绝不合并到 `main`。只在本地 commit 不算交付。

### 变更内容

| 位置 | 改前 | 改后 |
| --- | --- | --- |
| 工作流程终点 | … → **发布 assets** | … → **发布（推 `origin/codex-mac` + 发 assets）** |
| 发布方式 | 只讲打 tag + `gh release create` | 拆成两段：① `git push -u origin codex-mac`（远程 mac 分支，非 force）② tag + assets 上传 |
| 推送规则 | 默认不 push；用户要求时推 `codex-mac` 与 tag | 默认不 push，**唯一例外就是「发布」动作本身**；未到发布门槛前不 push；不推 `main`、不碰 `origin/codex` |
| 交付出口 | 交付出口 = Release assets | 交付出口 = **远程 `codex-mac` + Release assets** |
| code 模式段落 | 不合并到 main，最终发布 assets | 最终发布到远程 mac 分支 `origin/codex-mac` 并附 assets |

### 效果与验证方式

1. `grep -n "origin/codex-mac" AGENTS.md` → 分支策略与交付形态章节都能看到「推远程 mac 分支」的要求。
2. `git remote -v` + `git ls-remote --heads origin codex-mac` → 发布后应能看到远端 `refs/heads/codex-mac`，SHA 与本地 `codex-mac` 一致。
3. `gh release view v<version> --json assets` → assets 列表含 `clash-vpn-change-<version>-*.tar.gz` / `.dmg` 等，`sha256sum` 与 docs 一致。
4. 你可以随时说「先别发布」——发布门槛未过时我不会 push、不会打 tag。

### 影响与风险

- 纯规则 / 文案改动，**本次没有 push、没有打 tag、没有发 assets**，只多一条本地提交。
- 首次发布需 `gh` 已登录且有仓库写权限；缺工具或权限时按「先报告、等点头」处理。
- 远端从此会有 `codex-mac`（mac）与 `codex`（Linux）两条并行分支，`main` 不再接收两边改动；两边若改了同一文件，冲突只能在各自分支或未来的整合里解决。
- 若发布动作误推了 `main` 或 force push，属严重违规；回滚靠 `git push --force-with-lease` 之外的手段需先问。

### 回滚方式

- `git revert <本次提交>`（规则回滚，不影响已发 assets）。
- 撤销一次发布：`gh release delete v<version> --yes --cleanup-tag`（删 Release 与 tag），远端分支保留；如需删除远端分支 `git push origin --delete codex-mac`，**必须先问**。
- 仅撤销本地规则：`git checkout <该提交前> -- AGENTS.md`。

### 待确认

1. 远程分支名确认是 `codex-mac`（与本地同名）还是裸名 `mac`？当前按 `codex-mac` 写入规则，如需裸名我改一行并推 `git push -u origin codex-mac:mac`。
2. 是否每次发布都要求「推远程分支 + 发 assets」两段全做，还是小改动只推分支不发包？
3. release tag 命名：`v0.1.0` 还是带平台后缀 `v0.1.0-mac`（避免与 Linux 机器同名版本抢 tag）？

---

## 追加：远程分支定名 `mac` + 两档交付（2026-12-01）

### 结论

前面四个待确认项已由你敲定，规则落定如下：

| 决策 | 结果 |
| --- | --- |
| 远程分支名 | **`mac`**（本地 `codex-mac` → `git push origin codex-mac:mac`）；`origin/codex` 仍属 Linux 机器，不碰 |
| 推分支频率 | **每次都推**：每次需求提交后立即推 `codex-mac:mac`（非 force） |
| 发包条件 | **看当前版本是否合格**（有用户可感效果变化 / 版本号升级 / 包需更新），合格才走发包门槛 |
| 小改动 | 提交 + 推分支即可，**不打 tag、不发包** |
| tag 命名 | 加平台后缀：**`v<Cargo.toml version>-mac`**（如 `v0.1.0-mac`） |

### 变更内容

| 位置 | 改前 | 改后 |
| --- | --- | --- |
| 本地→远程映射 | 未定义（曾写 `origin/codex-mac`） | 固定 `git push origin codex-mac:mac`，远程分支名为 `mac` |
| 工作流程 | 提交 → 推分支 → 门槛 → assets | 提交 → **每次都推 `mac`** → 版本合格才 review/test/点头 → tag + assets |
| 门槛结构 | 单一「发布门槛」 | 拆成**两档交付**：① 推分支（每次都做，无门槛）② 发包（版本合格 + 三条门槛） |
| 门槛适用范围 | 所有发布动作 | 只约束发包；推分支不受门槛阻塞 |
| tag | `v<version>` | `v<version>-mac` |
| 推送规则 | 默认不 push，唯一例外是发布 | 推 `codex-mac:mac` 与 `v<version>-mac` tag 属常规动作；其它 push 需明确要求 |
| 未过门槛 | 停住、不发布 | 只推分支、停在 codex-mac，不打 tag、不发包 |
| 交付出口 | 远程 `codex-mac` + assets | 远程 `mac` 分支（每次）+ 合格版本的 `v<version>-mac` assets |

### 效果与验证方式

1. `git ls-remote --heads origin` → 应出现 `refs/heads/mac`，且与本地 `codex-mac` 的 SHA 一致；仍保留 `refs/heads/codex`（Linux）与 `main`。
2. `grep -n "codex-mac:mac\|v<version>-mac" AGENTS.md` → 分支策略与交付形态段落都能看到。
3. 下次小改动：我只提交并推 `mac`，不会打 tag；只有版本合格且你说「发包」，才会看到 `v<version>-mac` 与 Release assets。
4. `gh release list` → 未发包时应为空；发包后出现带 `-mac` 后缀的 tag。

### 影响与风险

- 纯规则 / 文案提交，无构建产物；本次仅按规则**推送 `codex-mac` → `origin/mac`**，不打 tag、不发 assets。
- 首次推 `mac` 是新建远程分支，会创建 `origin/mac`；`origin/codex` 与 `main` 不受影响。
- 两档交付依赖我判断「版本是否合格」；判断偏差时你可以一句话纠正（例如「这版不发包」）。
- tag 带 `-mac` 后缀后，Linux 机器用 `v<version>` 或自带后缀即可，两平台不会抢 tag。

### 回滚方式

- 规则回滚：`git revert <本次提交>`。
- 撤销远程 `mac` 分支：`git push origin --delete mac`（**需你点头**，属破坏性操作）。
- 撤销发出的 tag / Release：`gh release delete v<version>-mac --yes --cleanup-tag`。

### 待确认

1. 版本合格与否的判定口径是否就以「用户可感效果变化 / 版本号升级」为准？若你希望更严格（每个版本都必须发包），告诉我改成「版本改动必须发包」。
2. 我判断「小改动」时是否需要每次先报一句「本次按小改动处理，只推分支」再执行？（默认会这么做）

---

## 追加：发包与否只由你判断（2026-12-01）

### 结论

「版本是否合格」不再由我判断，**一律由你判断**：没收到你「这版要发包」的指示，我每次只做「提交 + 推 `mac` 分支」，且推之前先报一句档位再执行。

### 变更内容

| 位置 | 改前 | 改后 |
| --- | --- | --- |
| 发包条件 | 合格 = 有用户可感效果变化 / 版本号升级 / 包需更新（我自己判断） | **是否合格由用户判断，AI 不得自判**；没收到「要发包」指示就只推分支 |
| 交付流程 | 提交 → 推 `mac` → 合格时 review/test/点头 | 提交 → **先报档位** → 推 `mac` → 用户认定要发包才 review/test/点头 |
| 推之前先报 | 无 | 每次先报「本次按小改动处理：只推 `codex-mac:mac`，不发包」，再执行（你当场纠正才改档） |
| code 模式段 / 交付形态段 | 「版本合格时再发 assets」 | 「**是否发包由用户判断**，认定发包才发」 |

### 效果与验证方式

1. 下次我改完任何东西，回复里会先出现「本次按小改动处理：只推 `codex-mac:mac`，不发包」，然后才 push。
2. `git ls-remote --tags origin` → 不会有新 tag 出现（除非你说了发包）。
3. 你说「这版发包 / 发包吧」→ 我才会进 review → test → 等你点头 → 打 `v<version>-mac` 并发 assets。
4. `grep -n "由用户判断" AGENTS.md` → 分支策略、code 模式段、交付形态段三处都有。

### 影响与风险

- 纯规则 / 文案提交，无构建产物；本次仍只推 `mac`，不打 tag。
- 我失去「自判版本合格」的裁量权，好处是不会擅自发包；代价是你需要每条版本级改动都明确说一次发货。
- 若你说「发包」但 review / test 未做，我会提示缺哪一条门槛，不会直接发。

### 回滚方式

- `git revert <本次提交>`。
- 想恢复「我按版本号自动判断」：把发包子项改回「合格 = 有用户可感效果变化 / 版本号升级 / 包需更新」，并删掉「推之前先报」一条。

### 待确认

1. 「推之前先报」是**报完立即推**（当前写法），还是**报完等你确认再推**？默认报完立即推。
2. 你判断发包时，是否还要我顺带升 `Cargo.toml` 版本号（`update：bump 到 x.y.z`），还是版本号也由你指定？

---

## 追加：执行细节归 agent，你只决定「发不发安装包」（2026-12-01）

### 结论

分工定稿：**你只判断「是否发布安装包」**；其余全部执行细节（报完是否立即推、版本号要不要 bump、bump 到几、tag / asset 命名、发布说明写什么）由我自行抉择，不再逐项问你。

### 变更内容

| 项 | 结果 |
| --- | --- |
| 你的唯一判断点 | 是否发布安装包（「这版要发包 / 发包吧 / 出包」） |
| 推分支前报档位 | 报完**立即执行**，不等你确认 |
| 版本号 bump | 我自定（是否需要、bump 到多少），用户不参与 |
| tag / asset 命名 / 发布说明 | 我自定（tag 仍按 `v<version>-mac` 约定） |
| 未收到发包指示时 | 一律只做「提交 + 推 `codex-mac:mac`」 |

### 效果与验证方式

1. 以后我的回复固定含一句档位说明（如「本次按小改动处理：只推 `codex-mac:mac`，不发包」），并已同时完成 push，不需要你再点一次。
2. `git ls-remote --tags origin` → 只有你说过发包的版本才有 `v*-mac` tag。
3. `Cargo.toml` 版本号可能在我判断需要时自行 bump，提交里会体现，不影响你的判断方式。

### 影响与风险

- 纯规则 / 文案提交，无构建产物；本次只推 `mac`。
- 我获得版本号与发布细节的处置权，好处是流程不卡在你身上；风险是我可能把版本号 bump 得不符合你的预期，你可一句话纠正（如「别升版本」）。
- 发包仍需三条门槛（review / tests / 你点头），不会因为「细节自主」而绕过 review 与 test。

### 回滚方式

- `git revert <本次提交>`。
- 想收回版本号处置权：在分支策略「发包」子项里加回「版本号由用户指定」。

### 待确认

1. 无（按你的指示执行细节已归我，若某次判断不合你意，直接说一句即可）。
