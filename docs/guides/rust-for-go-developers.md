# 给 Go 开发者的 Rust 导读

用本项目的代码讲 Rust。先会用工具，再按顺序读几个文件，最后做几个小练习。

## 1. 工具对照

Rust 装在 `~/.cargo` 和 `~/.rustup`，没有改你的 shell 配置。新终端里先执行：

```bash
. "$HOME/.cargo/env"
```

想长期生效，把这一行加进 `~/.bashrc`。

| Go | Rust | 说明 |
| --- | --- | --- |
| `go build` | `cargo build` | 调试版在 `target/debug`；加 `--release` 才优化 |
| `go run .` | `cargo run -- serve` | `--` 后面是程序自己的参数 |
| `go test ./...` | `cargo test --workspace` | 单元测试就写在源文件底部 |
| `go vet`、`staticcheck` | `cargo clippy` | 建议很具体，适合学习 |
| `gofmt` | `cargo fmt` | |
| `go.mod`、`go.sum` | `Cargo.toml`、`Cargo.lock` | |
| `go get x` | `cargo add x` | |
| module、package | workspace、crate、`mod` | crate 是编译单位，`mod` 是文件级的包 |
| `go doc` | `cargo doc --open` | |

日常最快的循环是 `cargo check`：只检查类型，不生成程序。编译错误带编号，例如 `rustc --explain E0382` 会给出完整解释。

编辑器装 `rust-analyzer` 插件，相当于 `gopls`。

## 2. 概念对照

| Go | Rust | 在本项目里看 |
| --- | --- | --- |
| `if err != nil { return err }` | `?` | 几乎每个 `engine` 函数 |
| `(T, error)` | `Result<T, E>` | `engine/src/error.rs` |
| `nil` 指针 | `Option<T>`，必须先判断才能用 | `domain/src/status.rs` 的 `branch` |
| `interface` | `trait`，要明确写 `impl … for …` | `engine/src/ai/mod.rs` 的 `LanguageModel` |
| 带方法的 `struct` | `struct` 加 `impl` | `engine/src/git/mod.rs` 的 `Git` |
| `switch` 加常量 | `enum` 加 `match`，漏掉一种就编译不过 | `domain/src/conflict.rs` 的 `Segment` |
| `go f()` | `tokio::spawn(f())` | `workspace/mod.rs` 的 `summaries` |
| `chan T` | `mpsc::channel` | `app/src/api/stream.rs` |
| `select` | `tokio::select!` | 同上 |
| `sync.Mutex` | `Mutex<T>`，数据放在锁里面 | `workspace/mod.rs` |
| `defer mu.Unlock()` | 不用写，离开作用域自动释放 | `let (git, _guard) = …` |
| `context` 取消 | 丢弃 future 就是取消 | `app/src/api/mod.rs` 的 `finish_changes` 说明了它的副作用 |
| `//go:embed` | `rust_embed` | `app/src/assets.rs` |
| `foo_windows.go`、`//go:build` | `#[cfg(windows)]` | `app/src/install/mod.rs` |
| `http.Handler` 中间件 | `async fn(request, next)` | `app/src/trace.rs` |

## 3. 真正陌生的部分：所有权

Go 有垃圾回收，几个变量指向同一份数据没有问题。Rust 没有垃圾回收，规则是：**每份数据只有一个主人，主人离开作用域，数据就释放。**

| 写法 | 含义 |
| --- | --- |
| `name: String` | 把数据交给你，之后我不能再用 |
| `name: &str`、`&Git` | 借给你看，不能改 |
| `&mut T` | 借给你改，期间别人不能碰 |
| `.clone()` | 复制一份给你 |
| `Arc<T>` | 多个任务共享，最后一个用完才释放 |

看 `summaries` 里的循环：每个任务可能比函数活得更久，不能只“借”，所以先 `Arc::clone`，再用 `async move` 把副本交给任务。Go 会让数据自动逃逸到堆上，Rust 要你写出来。

初学时遇到“borrowed value”之类的错误，先用 `.clone()` 通过，再想能不能改成借用。本项目也是这样写的，没有追求零复制。

## 4. 阅读顺序

1. `crates/domain/src/advice.rs`：结构体、枚举、判断和测试，没有异步，也没有借用难题。
2. `crates/domain/src/conflict.rs`：用枚举做状态机，注意 `match` 如何覆盖所有情况。
3. `crates/engine/src/git/run.rs`：`async`、启动进程、`Result` 和 `?`。
4. `crates/engine/src/ai/mod.rs` 和 `ai/chat.rs`：一个 trait 和它的一种实现。
5. `crates/engine/src/workspace/mod.rs`：`Arc`、`Mutex`、并发任务。
6. `crates/app/src/api/changes.rs`：HTTP 处理函数，和 Go 的 handler 很像，参数由类型决定从哪里取。

## 5. 练习

每个都很小，做完运行 `scripts/check.sh --quick`。

1. **加一条规则**：在 `advice.rs` 的 `is_main_line` 里加上你常用的主干分支名，并补一个测试。
2. **加一个提供商**：在 `ai/catalog.rs` 的 `PROVIDERS` 里加一行。`..COMPATIBLE` 表示其余字段用默认值。
3. **加一个错误码**：在 `codes.rs` 登记一个新编号，再在 `failure.rs` 的 `RULES` 里识别一条你遇到过的 Git 报错。漏掉登记或译文时，测试会告诉你缺什么。
4. **体验穷尽检查**：给 `SideRole` 加一个新值，不改别处，运行 `cargo check`，看编译器如何列出所有要处理的位置。看完再撤销。

## 6. 卸载

只删工具链，不影响项目：

```bash
rustup self uninstall
```
