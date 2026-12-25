# T105 桌面实验

状态：部分完成，按用户要求暂缓余下的性能与人工走查　　最后更新：2026-12-25

## 桌面观察

基于 T103 `dc40fb7` 加本次未提交原型。使用[固定样本](../../benchmarks/scenarios.md)，Mac16,6、M4 Max、36 GiB、本地 APFS、macOS 27.3.1 (26C91)、WebKit 22626.1.17.11.7，接电。主屏 3024 × 1964，窗口报告 1512 × 982 逻辑点、2 倍缩放、内容区 1245 × 769，系统刷新模式未确认。Tauri 系统 WebView，纯文本，无助手、无语法扩展、无后台索引，Bun 压缩构建和 Cargo `measure` 优化构建。

| 观察 | 实测和局限 |
|---|---|
| 构建与首次拉起 | 首次宏展开缺少 RGBA 图标，构建脚本补入单色像素后通过。受限终端连接图形服务报错，约 50 秒未收到 ready 后手工中断。此尝试不纳入正常启动分布 |
| PF-1 | 用户从本机终端分别启动 S1、S2、S4 各 1 次。进程创建到宿主收到 ready 分别为 430.687、440.598、494.576 ms。由 `ri_proc_start_abstime` 和 Mach 连续运行时钟换算。缺少真实文字及首次按键上屏时刻、5 轮预热、30 轮冷进程与重启首开。不能判定达标 |
| PF-2 | S0 未运行。进程快照程序已在本地取得物理占用与 RSS，未归属的 WebKit 只列候选。`footprint` 在受限终端报无权限。未得到整树、共享去重与完整时序 |
| PF-6 | S1 首轮记录序号 1–80，匹配 36、未匹配 44。匹配的全是偶数序号。对这 36 个事件，DOM 按键到视图更新回调的 P50、P95、峰值为 5、11、12 ms，到下一次动画回调为 6、12、14 ms。回调不证明上屏。S2 为 0 次。两场景均未达到 100 次有效实键，未匹配原因在首轮没有细分，不能推断编辑器丢字或用子集报通过 |
| 屏幕 | 三次各记录 60 个动画帧间隔。S1、S2、S4 的 P50 / P95 / 峰值分别为 17 / 18 / 27、17 / 18 / 35、17 / 17 / 28 ms。按升序第 ceil(q × n) 个样本，无硬件刷新率结论 |
| D1、D2 | 用户确认 x 与退格能正常显示。记录到一次打开分屏。中文候选、确认取消、撤销重做、两视图同步与独立滚动待用户判断。S4 加载完成，横滚到尾、实际取消、日志末行和特殊文件走查待验 |
| 对照 | 本机 VS Code 1.151.0、Zed 1.33.0 签名有效，已核对独立数据目录参数。只运行了帮助命令，未测等价窗口与输入，不比较优劣 |

首轮可执行文件 SHA-256 为 `92ed0c018c97105c3301837a64b59a7638b4845316fd7557f43fe9e05eb55b02`。之后细分未匹配原因，补记事件和状态时刻，未重测或修订旧结果。本机临时目录 `walk-1798177790` 中的三份原始计时记录仅含数字和枚举，未提交。校验时按 S1、S2、S4 顺序使用以下 SHA-256。

```text
a8cdfc7397531ca56ac3adea6ba8ee1e4408dcabe45d1f2ac77bdeda08fa212f
25fdb0006e9a225c1125aa44d9ba1ca678e95403dd2d5bc752ceb37a35452c0d
9feb4a594fed1438ee9c69f6bffb3a8a00e3607cc1636b058bc0292e676d1092
```

## 复现

从仓库根运行。生成数据放在临时目录。先安装两份锁文件指定的依赖。Rust 构建必须在前端构建之后运行。无图形服务的终端只做前两步。

```sh
(cd benchmarks/desktop && bun install --frozen-lockfile --ignore-scripts && bun build.ts)
(cd benchmarks/desktop && bun test && cargo test --locked && cargo build --profile measure --locked)
samples=$(bun benchmarks/fixtures/run.ts generate | tail -1)
out=$(mktemp -d)
sh benchmarks/desktop/walk.sh "$samples" "$out/walk"
```

D1、D2 的步骤见[场景](../../benchmarks/scenarios.md)。测 S0 时以 `EDDIE_SAMPLE_DIR="$samples/S0" benchmarks/desktop/target/measure/eddie-desktop-probe` 启动。在就绪后静置 60 秒，再每秒用 `benchmarks/desktop/target/measure/usage <测试实例PID>` 记录 30 次。只比较同一 PID 和启动标识。跨进程共享和父子关系不明时须另取归属及去重证据。正式批次按场景轮换三款应用，在新的独立临时目录为两款对照工具指定 `--user-data-dir`，VS Code 另用 `--disable-extensions` 和独立 `--extensions-dir`。不得关闭个人窗口或覆盖用户配置。

证据级别为本机文件、应用进程、单轮 WebView 诊断和用户部分观察。四项 Bun 测试验证分块、取消、编码、按键匹配，三项 Rust 测试验证限界、日志和进程归属。正式性能与交互结论仍按[原门槛](../plans/editor.md#阶段-1-先验证最影响选型的风险)判定。
