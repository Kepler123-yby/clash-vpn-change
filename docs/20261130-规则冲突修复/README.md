# 规则自查冲突修复（H1–H5 / M1–M7 / L1–L3）

> 主题：上一轮 review 报出的 15 条规则冲突全部修完。本文是交付说明，你不需要读 `AGENTS.md`。

## 结论

上一轮 review 的 5 条高危、7 条中危、3 条低危冲突已全部修掉。核心变化是：规则从「一套绝对禁令」变成「禁令 + 分派条件 + 例外授权 + 闭环」，并消除了 3 处自相矛盾。

## 变更内容（逐条对照）

### 高危

| # | 原问题 | 修复后 |
| --- | --- | --- |
| H1 | review 强制走 OCR，但 OCR 排除 `.md`（`unsupported_ext`），规则不可执行 | review 按文件类型分派：源码必须走 OCR；纯 md/规则文件允许宿主直审，**但必须声明降级原因 + 列覆盖清单** |
| H2 | 铁律 4「必须落 docs」 vs docs 章节「可不写」 | 铁律 4 改为「产生行为/产物变化必写；无变化可不写，但回复里说明原因」 |
| H3 | plan 可写文档 vs 铁律 3「只能 code/test 改文件」 | 铁律 3 加例外：plan 默认零落盘，写 `plan.md` 须先问；plan 章节同步补「默认零落盘」 |
| H4 | main 上已有规则生效前的直提（`9edc54e`），未定义如何处理 | 新增：生效前 main 提交视为历史、不追溯；要收口须你明确授权 `git reset --hard`，AI 不得自行改 main 历史 |
| H5 | 合并门槛单向，review 发现 critical 后无下一步 | 新增回环：review 出 critical/high → 回 code 在 codex 修 → 重跑 test → 重新 review，直到无阻塞级 findings |

### 中危

| # | 修复后 |
| --- | --- |
| M1 | 技能路径不再硬编码：按 `$CODEX_HOME/skills` → `~/.codex/skills` → 仓库 `.agents/skills` 顺序探测，都没有则跳过并说明 |
| M2 | 「不落盘」改为「不得修改仓库文件；工具缓存/日志/临时 diff 不算落盘」 |
| M3 | 提交范围新增例外：同一 `docs/<主题>/` 内已有文件的追加修改算本次生成内容 |
| M4 | 明确「纯文档/规则改动仍走 code 模式，用 `docs：` 类型」 |
| M5 | 汇报格式改为 5 项（新增「交付文档路径」），并声明详细内容以 docs 为准、不重复展开 |
| M6 | 版本单一真源：`Cargo.toml` 的 version，rpm/dmg 产物名必须一致，每版在 docs 写变更摘要 |
| M7 | `dist/` 默认忽略；用户要求入库时用 `git add -f` 并在 docs 说明 |

### 低危

| # | 修复后 |
| --- | --- |
| L1 | 铁律 2 明确 test 模式的额外权限是「新建 `scratch_*` 临时文件并跑新用例」，不再是“所有模式都能跑测试”的模糊表述 |
| L2 | review 触发词补「评估…」「评审…」 |
| L3 | 新增推送策略：默认不 push；要求时只推 `codex`（非 force），`main` 仅在已合并且你明确要求后推送 |

## 效果与验证方式

1. 看规则全貌：`grep -n '^## ' AGENTS.md` —— 小节顺序为 模式判定 → code → 提交 → docs → 交付形态 → 分支 → plan → review → test → Rust → 技能 → 速览 → 汇报。
2. 验证 H1：下次让它 review 一个 `.rs` 文件，报告里应出现 OCR 的 preview 数据；review 纯 md 时应显式写「OCR 不支持 md，宿主直审，覆盖 N/N」。
3. 验证 H5：review 报出 critical 后，它应主动说“回 codex 修，修完重跑 test 再 review”，而不是直接问你要不要合并。
4. 验证 M1：`echo $CODEX_HOME` 为空时，应回退到 `~/.codex/skills`。
5. 看本次提交：`git show --stat HEAD`。

## 影响与风险

- 规则文本变长（约 +40 行），但每条禁令现在都有明确适用条件，减少“规则被静默违反”。
- H1 的“允许宿主直审 md”是唯一放松点，风险是文档审查质量依赖我的自觉；已用“必须披露覆盖清单”约束。
- H4 未动 git 历史，main 上的 `9edc54e` 仍在，属已知遗留。

## 回滚方式

- 整体回滚：`git revert <本次提交>`。
- 单条规则：编辑 `AGENTS.md` 对应小节即可，各条修复互不依赖。

## 待确认

1. H4 是否要我收口（把 `9edc54e` 迁到 codex，需 `git reset --hard main`，属改历史操作）？
2. H1 的“md 走宿主直审”是否接受？若你要求 md 也走 OCR，需要给 OCR 配 provider 或自定义 `--rule`。
3. 下一步是否进 plan 模式，出「Clash 测速 + 地区过滤」的 Rust 实现方案（≥2 路线）？
