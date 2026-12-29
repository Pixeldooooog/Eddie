# 多语言阅读与语义服务证据

状态：部分完成，Go、Clang 与 Swift 有本机结果　　最后更新：2026-12-29

## 方法与边界

样本和方法见[识别与位置样本](../../tests/fixtures/languages/)与[本机服务复现](../../tests/live/languages/README.md)。设备沿用 T101，macOS 27.3.1，Apple Silicon。2026-12-25 使用调试构建，T908 对应提交 `35290cb`。每行只列一次独立合成项目观测，无桌面与整树采样。首次服务会受系统开发工具转发、缓存和受限环境影响。没有推断 PF 指标或日常可靠性。

## 真实服务器

- gopls 0.22.0，Go 1.27.1。Apple clangd 和 clang 21.0.0，构建 2100.5.3.3。Swift 6.4.4，SourceKit-LSP 不接受 `--version`，初始化也未提供独立版本，记为未知。Xcode 工具显示文件事件与缓存目录警告。
- Go、C、C++、Objective-C 均协商 UTF-16。首次定义落到正确目录内的目标和精确起点，修改缓冲区后诊断定位到未知符号的起点。工具返回悬浮说明、一个文档符号和一项入站调用。四个格式化操作返回可在编辑区确认的差异。没有可审查的代码动作，不能断言该能力通过。
- Go 返回两条引用，三种 Clang 模式各一条。Clang 的引用未覆盖头文件内的声明，均为部分。补全仅核对经过过滤后有候选。下表的内存按服务主进程物理占用字节记录，不含子进程、缓存和 WebView。

| 模式 | 宿主只读 μs | 启动握手 ms | 首次定义 ms | 问题出现 ms | 补全数 | 两文件改名预览 | 主进程字节 | 关闭至回收 ms |
|---|---:|---:|---:|---:|---:|---|---:|---:|
| Go | 216 | 46 | 53 | 227 | 45 | 定义和调用均含新名称 | 120586912 | 462 |
| C | 54 | 1337 | 10 | 230 | 38 | 同上 | 98828744 | 1 |
| C++ | 48 | 12 | 10 | 230 | 81 | 同上 | 95044064 | 1 |
| Objective-C | 56 | 12 | 11 | 230 | 45 | 同上 | 98812384 | 1 |
| Swift | 96 | 1386 | 请求 58 ms 后失败 | 未测 | 未测 | 未测 | 未测 | 异常退出，进程已回收 |

四种成功用例均核对预览后磁盘逐字未变、显式停止后主进程号消失、基础读取正常。Go 关闭耗时接近有界退出等待，未证明服务自主优雅退出。Swift 在首个语义请求时服务失效，单独定位时见 `SOURCEKITD FATAL ERROR: Service is invalid`。在当时受限环境可复现，原因未定。失败后只读打开仍正常，未用模拟服务替代此项。

### 修复与局限

初测 gopls 给未打开的目标返回版本 0，原实现按版本不匹配拒绝。clangd 只交付调用处，遗漏定义。保留原来的拒绝条件，改为受限同步关联文件并在同一版本上检查已知定义。仅开启动态索引时，clangd 可再从唯一声明请求编辑，逐项核实原始符号和调用位置后合并。若不一致则拒绝。复测均得到两份实际文件的预览。未覆盖大型多模块、生成代码、复杂方言、宏展开或不完整编译数据库。

## 模式矩阵

`bun test apps/desktop/test/editor` 和 `cargo test --offline --locked -p eddie-host --lib symbols` 对每个[固定样本](../../tests/fixtures/languages/samples.json)核对模式、CodeMirror 解析与本地声明。词法通过指该样本能解析出标记，声明通过指有可跳转的近似声明。未对所有词法、符号正确性和缩进做全量验收。SDK 探测只代表找到同名可执行文件，系统转发器不表示 SDK 配置正确。未下载工具。

| 模式 | 固定样本 | 语言服务 | 工具探测 | 真实语义结果 |
|---|---|---|---|---|
| TypeScript | 识别、词法和近似声明通过 | typescript-language-server | node 已找到 | 未测，未找到服务端 |
| TSX | 识别、词法和近似声明通过 | typescript-language-server | node 已找到 | 未测，未找到服务端 |
| JavaScript | 识别、词法和近似声明通过 | typescript-language-server | node 已找到 | 未测，未找到服务端 |
| JSX | 识别、词法和近似声明通过 | typescript-language-server | node 已找到 | 未测，未找到服务端 |
| Go | 识别、词法和近似声明通过 | gopls | go 已找到 | 部分通过，见上表 |
| Java | 识别、词法和近似声明通过 | jdtls | javac 已找到 | 未测，未找到服务端 |
| Python | 识别、词法和近似声明通过 | pyright-langserver | python3 已找到 | 未测，未找到服务端 |
| Rust | 识别、词法和近似声明通过 | rust-analyzer | cargo 已找到 | 未测，未找到服务端 |
| Swift | 识别、词法和近似声明通过 | sourcekit-lsp | swift 已找到 | 复测定义通过，诊断未通过 |
| C | 识别、词法和近似声明通过 | clangd | clang 已找到 | 部分通过，见上表 |
| C++ | 识别、词法和近似声明通过 | clangd | clang 已找到 | 部分通过，见上表 |
| Objective-C | 识别、词法和近似声明通过 | clangd | clang 已找到 | 部分通过，见上表 |
| C# | 识别、词法和近似声明通过 | csharp-ls | dotnet 未找到 | 未测，未找到服务端 |
| Kotlin | 识别、词法和近似声明通过 | kotlin-language-server | java 已找到 | 未测，未找到服务端 |
| HTML | 识别、词法和近似声明通过 | vscode-html-language-server | node 已找到 | 未测，未找到服务端 |
| CSS | 识别、词法和近似声明通过 | vscode-css-language-server | node 已找到 | 未测，未找到服务端 |
| Vue | 识别、词法和近似声明通过 | vue-language-server | node 已找到 | 未测，未找到服务端 |
| Svelte | 识别、词法和近似声明通过 | svelteserver | node 已找到 | 未测，未找到服务端 |
| JSON | 识别、词法和近似声明通过 | vscode-json-language-server | node 已找到 | 未测，未找到服务端 |
| YAML | 识别、词法和近似声明通过 | yaml-language-server | node 已找到 | 未测，未找到服务端 |
| TOML | 识别、词法和近似声明通过 | taplo | 未指定 | 未测，未找到服务端 |
| XML | 识别、词法和近似声明通过 | lemminx | java 已找到 | 未测，未找到服务端 |
| Markdown | 识别、词法和近似声明通过 | marksman | 未指定 | 未测，未找到服务端 |
| SQL | 识别、词法和近似声明通过 | sqls | 未指定 | 未测，未找到服务端 |
| Shell | 识别、词法和近似声明通过 | bash-language-server | bash 已找到 | 未测，未找到服务端 |
| Dockerfile | 识别、词法和近似声明通过 | docker-langserver | node 已找到 | 未测，未找到服务端 |
| 纯文本 | 文本降级通过，不提供结构 | 无候选 | 未指定 | 未接入语义服务 |
| Ruby | 识别、词法和近似声明通过 | ruby-lsp | ruby 已找到 | 未测，未找到服务端 |
| PHP | 识别、词法和近似声明通过 | intelephense | php 未找到 | 未测，未找到服务端 |
| Lua | 识别、词法和近似声明通过 | lua-language-server | lua 未找到 | 未测，未找到服务端 |
| Scala | 识别、词法和近似声明通过 | metals | java 已找到 | 未测，未找到服务端 |
| Dart | 识别、词法和近似声明通过 | dart | dart 未找到 | 未测，未找到服务端 |
| Zig | 识别、词法和近似声明通过 | zls | zig 未找到 | 未测，未找到服务端 |
| R | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| Perl | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| Elixir | 识别、词法和近似声明通过 | elixir-ls | elixir 未找到 | 未测，未找到服务端 |
| Haskell | 识别、词法和近似声明通过 | haskell-language-server-wrapper | ghc 未找到 | 未测，未找到服务端 |
| Protobuf | 识别、词法和近似声明通过 | buf | 未指定 | 未测，未找到服务端 |
| GraphQL | 识别、词法和近似声明通过 | graphql-lsp | node 已找到 | 未测，未找到服务端 |
| INI | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| Makefile | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| Clojure | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| CMake | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| Groovy | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| PowerShell | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |
| Terraform | 识别、词法和近似声明通过 | 无候选 | 未指定 | 未接入语义服务 |

## 12 月 29 日 Swift 复测

解除终端限制后执行 `cargo run --offline --locked -p eddie-host --example language-check -- --synthetic swift`。握手 581 ms，精确定义首次命中 401 ms，补全 160 项、文档符号 2 项，悬浮信息、格式化和单文件改名预览有结果，磁盘未变。5143 ms 内未取得预期诊断，引用为 0，不能判定完整语义通过。服务主进程物理占用 13386232 B，3 ms 后回收，基础读取仍可用。

## 验证缺口

[合成服务](../../tests/contracts/lsp/)验证消息错误、越界、重复或过期结果、命令拒绝和文档同步。[宿主用例](../../crates/eddie-host/src/lsp/tests.rs)还核对真实临时文件的局部接受、取消和票据重放拒绝。这些是受控协议测试。A05 的桌面交互、完整项目、服务重连、8 小时稳定性、多服务资源回收、其他语种和 SDK 兼容仍未验证。
