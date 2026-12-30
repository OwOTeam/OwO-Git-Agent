# “自动”档里的只读命令为什么还要批准

2026-12-30 已查代码和现行协议，权限行为照旧。12 月 28 日的 Windows 任务没有现场诊断，单凭弹窗次数无法确定当时触发了哪条规则。

## 谁在问

- **Codex 决定要不要批准，OwO 显示需要用户回答的请求。** 订阅任务的“自动”发送 `workspace-write`、`on-request`、`auto_review`。API 和本地模型任务改用 `user` 审核，收到请求就由用户决定。[启动设置](../../crates/engine/src/agents/codex/mod.rs#L32-L54) · [档位](../../crates/engine/src/agents/codex/mod.rs#L102-L114) · [OpenAI Auto-review](https://learn.chatgpt.com/docs/sandboxing/auto-review#when-it-triggers)
- OwO 收到 `item/commandExecution/requestApproval` 才为普通 Codex 命令创建批准条目。它只略过已确认会由 Git 替身接着问的特定写操作。`Get-Content` 这类纯文件读取不走 Git 预演。[协议接收 `Run::asked`](../../crates/engine/src/agents/codex/turn.rs#L235) · [转交 `follow_task`](../../crates/engine/src/workspace/tasks/turn.rs#L247) · [判断 `is_asked_later`](../../crates/engine/src/workspace/tasks/wishes.rs#L212) · [钩子分支](../../crates/engine/src/hold/program.rs#L95-L116)
- Codex 0.180.0 在 Windows 沙箱后端被禁用、文件系统仍有限制时，对未命中规则的命令采取保守策略。`on-request` 下连普通读取也可能进入审核。沙箱可用时，未匹配规则、未被判为危险且未请求提权的命令通常在沙箱内直接运行。显式审批规则、提权请求和审核对象也会影响是否弹窗。[Codex 源码](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/exec_policy.rs#L815-L893)
- Windows 有原生沙箱，能否使用取决于设备、配置和管理策略。重现时先查 `windowsSandbox/readiness` 和任务实际档位、模型来源，再对照 Codex 审批请求的原因与生效规则。比如同一个 `Get-Content -LiteralPath .\README.md`，比较订阅任务和本地模型任务收到哪些请求。[Windows 沙箱](https://learn.chatgpt.com/docs/windows/windows-sandbox) · [App Server 就绪查询](https://learn.chatgpt.com/docs/app-server#windows-sandbox-setup-windowssandboxsetupstart)
- Claude Code 是另一条路。订阅任务用它的 `auto`，转发任务用 `default`。OwO 收到 Claude 的 MCP 审批请求后，转发的“自动”只会为明确的工作区内编辑直接同意，其他请求按当前规则处理。[Claude 启动参数](../../crates/engine/src/agents/claude/mod.rs#L67-L112) · [MCP 审批](../../crates/engine/src/workspace/tools/approval.rs#L17-L51)

## 能不能可靠地认出只读命令

通用 shell 命令不能靠名称或 `commandActions` 可靠认定为只读。`Get-Content` 可以被同名函数替换，参数可能求值，管道或重定向也可能写文件。即使确实只读，目标也可能是项目外路径或密钥。Codex 的 `commandActions` 是展示用的解析分类。[App Server Items](https://learn.chatgpt.com/docs/app-server#items) · [Codex 分类器](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/shell-command/src/parse_command.rs#L36-L50)

## 两种做法

1. **先诊断并恢复可用的原生沙箱。** 保留当前审批规则。比如原本逐次弹窗的仓库内文档读取，在沙箱能执行后重新量一次。遇到设备或组织策略限制仍需询问，显式规则和真正的提权请求也仍可能出现。
2. **为常见读取提供专用工具。** 如果仍常弹窗，给任务一个只接收项目相对路径和行范围的读文件工具。比如用它读取 `README.md` 前 20 行。沿用项目读取许可，按实际路径检查边界，限制长度和遮盖密钥。需要走新入口和测试，智能体仍可能选用 shell，普通 shell 请求继续走原审批。

## 要所有者定

是否先在出现问题的 Windows 上验第 1 种，然后按剩下的弹窗频率决定要不要做第 2 种？推荐先用同一条 `Get-Content` 比较沙箱就绪前后的表现，再决定是否增加专用读文件工具。
