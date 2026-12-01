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
