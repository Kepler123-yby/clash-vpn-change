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
| 分支 | 代码只在 `codex` 分支；main 保持干净 |
| 文档 | 每次交付写 `docs/<日期>-<主题>/README.md`，本文即首例 |

## 效果与验证方式（你可自行验证）

1. 模式是否生效：下次对我说「验证一下这个改动」 → 应进入 review 且不修改任何文件。
2. 提交格式：`git log --oneline -5` → 每条形如 `update：xxx`（全角冒号）。
3. 分支隔离：`git branch -vv` → 新代码提交只出现在 `codex`，`main` 不动。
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

## 2026-12-02 分支调整

### 结论

本地在 `codex` 编辑和提交，发布时直接快进远端 `main`。GitHub 上的 `codex` 分支已删除。

### 变更内容

`AGENTS.md` 更新了分支策略。审查、测试和用户明确授权仍是发布条件。当前仓库的本地 `codex` 跟踪 `origin/main`，`push.default` 已设为 `upstream`。获准发布时使用 `git push origin codex:main`。

### 效果与验证方式

- `git branch -vv` 应显示当前分支 `codex` 跟踪 `origin/main`。
- `git ls-remote --heads origin main codex` 应只返回 `refs/heads/main`。在 `codex` 上运行 `git push --dry-run --porcelain` 应显示 `refs/heads/codex:refs/heads/main`。
- `cargo fmt`、`cargo clippy --all-targets -- -D warnings` 和 `cargo test` 均通过，共 45 项测试。
- 安装包沿用 `dist/0.1.7/` 的 x86_64、ARM64 通用包和 x86_64 RPM。本次复核了 SHA-256、归档内容以及 x86_64 版本输出。RPM 在临时数据库中跳过磁盘空间检查后通过安装干跑，系统级干跑需要 `sudo` 认证。文件名、大小、SHA-256 及安装、升级、卸载和自验命令见 [0.1.7 交付说明](../20261130-多vpn兼容/0.1.7.md)。

### 影响与风险

原远端 `codex` 的提交已包含在远端 `main` 历史中。其他已有克隆可运行 `git fetch --prune origin` 更新远端引用。若远端 `main` 前进，先同步到本地 `codex` 并复验，再发布。

### 回滚方式

在本地 `codex` 用 `git revert <本次提交>` 恢复规则。要恢复此前的本地 Git 配置，运行 `git config --local --unset push.default` 和 `git branch --unset-upstream codex`。如用户明确要求恢复已删除的远端分支，运行 `git push origin c29f88c132d1cde8e6ec38e80602d26ed7460804:refs/heads/codex`。

### 待确认

本次规则提交留在本地 `codex`。发布需完成约定的验证并取得明确授权。

## 2026-12-02 工作分支改为 maomaoyun-linux

### 结论

以后在本地 `maomaoyun-linux` 修改和提交，获准发布时推送到 `origin/maomaoyun-linux`。

### 变更内容

从本地 `codex` 创建并切换到 `maomaoyun-linux`，继承已有提交。本地配置的上游是 `origin/maomaoyun-linux`。`AGENTS.md` 的开工、提交、审查修复和发布命令均使用 `maomaoyun-linux`。

### 效果与验证方式

- `git branch --show-current` 返回 `maomaoyun-linux`。`git push --dry-run --porcelain` 已确认 `refs/heads/maomaoyun-linux:refs/heads/maomaoyun-linux`。
- `cargo fmt`、`cargo clippy --all-targets -- -D warnings` 和 `cargo test` 均通过，共 45 项测试。
- 沿用 `dist/0.1.7/` 的两个 Linux 通用包和 x86_64 RPM，已复核摘要。文件名、大小、SHA-256 和安装、升级、卸载、自验命令见发布文档。[0.1.7 交付说明](../20261130-多vpn兼容/0.1.7.md)

### 影响与风险

首次获准发布时，`git push -u origin maomaoyun-linux:maomaoyun-linux` 会创建远端同名分支。在此之前，Git 会显示上游引用暂不可用。

### 回滚方式

`git switch codex` 可切回原工作分支及其规则。若规则已经发布，可使用 `git revert` 按提交的相反顺序撤销本次分支和发布目标两项变更。

### 待确认

规则提交留在本地，等待发布授权。
