# AGENTS.md

## 项目与验证

- 本仓库是 Alacritty 的 fork, Rust workspace(edition 2024)实现的跨平台 OpenGL 终端模拟器, 需兼容 MSRV Rust 1.85.0
- 用 `cargo test` 和 `cargo clippy --all-targets` 验证改动
- `rustfmt.toml` 含 unstable 选项, 必须用 `cargo +nightly fmt` 格式化, 提交前跑 `cargo +nightly fmt -- --check`
- CLI 选项变更后需同步重新生成 `extra/completions/*`, 否则 `cargo test` 的 completions 测试会失败

## 通用规范

- fork 改动保持聚焦, 不重构无关的上游代码, 沿用上游的 Rust 风格
- 错误要么处理掉, 要么带上下文向上返回, 不吞错误, 也不在每层重复 log
- 先读相关现有代码, 复用已有结构和工具函数; 只改任务需要的部分, 顺手发现的无关问题单独说明
- 只保留完成当前任务所需的代码: 不写防御性校验, 不做过度设计, 无调用代码(含只被测试引用的导出)立即删除
- 非必要不写注释; 提示词和错误信息统一用英语
- 测试要真实反映代码行为: 出现问题就修实现, 不放宽断言掩盖问题

## 开发流程

- 先补齐测试并确认本次范围通过, 再本地提交; 一个改动对应一个 commit, 测试和文档改动放在同一个 commit 里
- commit 信息格式为 `<type>(<scope>): <简短说明>`; review 修改需要合并回原提交
