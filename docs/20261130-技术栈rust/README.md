# 技术栈定为 Rust

> 主题：项目实现语言确立。本文是交付说明，你不需要读代码或配置文件。

## 结论

本项目实现语言确定为 **Rust**（edition 2021，cargo 工程）。规则与 README 已同步，后续所有实现、依赖、验证都按 Rust 生态走。

## 变更内容

| 文件 | 改了什么 |
| --- | --- |
| `README.md` | 删除“技术栈待补充”，新增「技术栈」小节：Rust edition 2021 + 三道质量门禁；待补充项收缩为目录结构/运行命令/依赖选型 |
| `AGENTS.md` 项目速览 | 语言行改为 Rust（cargo 工程）；现状补上 `docs/`；待补项去掉技术栈 |
| `AGENTS.md` 新增「Rust 约定」 | 见下 |

`Rust 约定` 要点：

- 源码 `src/`，测试 `tests/` + `#[cfg(test)]`。
- **自检三道关**：`cargo fmt` → `cargo clippy --all-targets -- -D warnings` → `cargo test`，全绿才算完成、才提交。
- 错误处理：`thiserror` / 自定义 enum，二进制入口可 `anyhow`；不用 `unwrap()`/`expect()` 处理可预期错误，不拿 `panic!` 做流程控制。
- 禁 `unsafe`，除非讲明理由并获准。
- 新增 crate（HTTP 客户端、异步运行时、序列化等）**必须先报名字与理由**，不静默加依赖。

## 效果与验证方式

1. 看语言落地：`ls Cargo.toml` —— 目前尚未创建，等你确认依赖后由 code 模式生成。
2. 看门禁是否被遵守：以后每次交付的 docs 都会写“三道关”的实跑结果；也可自己 `cargo fmt --check && cargo clippy -- -D warnings && cargo test`。
3. 看依赖是否被偷偷加：`git log -p -- Cargo.toml`，任何新增 crate 都应有对应的 docs 说明与你的批准。

## 影响与风险

- Rust 带来编译期保证与单文件二进制，但开发迭代比脚本慢；地区筛选、测速并发这类逻辑需要提前想清楚异步模型（tokio vs 同步 + 线程）。
- `clippy -D warnings` 会让风格问题直接卡住提交，属有意为之，代价是偶发的额外修修补补。
- 未定项：异步运行时与 HTTP 客户端选型（tokio + reqwest 是常见组合，但会影响二进制体积与编译时间）。

## 回滚方式

- 单文件回滚：`git revert <本次提交>`。
- 仅撤销规则：编辑 `AGENTS.md` 删除「Rust 约定」小节。

## 待确认

1. 异步方案：**tokio + reqwest**（生态最顺）还是同步 `ureq`（编译快、依赖少、测速并发用线程池）？
2. 是否现在就由 plan 模式出「Clash API 测速 + 地区过滤」的 Rust 实现方案（brainstorm ≥2 路线）？
