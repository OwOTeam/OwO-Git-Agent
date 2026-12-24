# ADR-0003 — 用三种协议接入所有模型

- 状态：Accepted
- 日期：2026-12-24

## 背景

所有者使用 Claude、OpenAI 和 DeepSeek，也想接本地模型，其他提供商无法测试。

## 决策

- Claude：官方 Rust SDK（`anthropic`），Messages API。
- OpenAI：Responses API，这是 OpenAI 对新项目的建议，并设 `store: false`。
- 其他：Chat Completions。新增一家只需在 `ai/catalog.rs` 加一行。

模型列表从提供商实时获取，代码里只保留一个默认值。需要程序读取的回答（冲突建议）附带 JSON schema；不支持 schema 的提供商把 schema 写进提示词，回答统一再校验一遍。

使用官方 Claude 接口且模型支持时，开启服务端 `fallbacks: "default"`：正常代码被安全过滤误拦时，由另一个 Claude 模型回答。

## 后果

- 引擎的直接依赖超过规范建议的 5 个：多出的是 SDK、HTTP 客户端和密钥环，自己实现风险更大。
- `anthropic` 仍是 0.x 测试版，升级小版本可能要改 `ai/anthropic.rs`，影响限制在这一个文件。
- AI 目前没有工具调用，只读快照、只给建议。要让它执行操作，需要另写 ADR 说明确认机制。

## 备选

- **全部用 OpenAI 兼容格式**：代码更少，但 Claude 和 OpenAI 的结构化输出、思考强度等能力会受限。
