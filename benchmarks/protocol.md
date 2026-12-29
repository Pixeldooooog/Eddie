# 性能和恢复采样协议

状态：使用中　　最后更新：2026-12-29

采用[固定场景](scenarios.md)与[全部原预算](../docs/specs/performance.md)。各次保留设备、系统、屏幕、供电、样本摘要、版本、构建档、服务集和冷暖条件。单条记录包含场景、指标、单调起止时间、单位、结果、失败原因与证据类型。5 轮预热后独立冷启至少 30 次，交互每项至少 100 次。按最近秩报告成功样本中位、p95、峰值与失败数。未采集、失败、样本不足均不可判通过。

内存以进程启动标识及父子关系归属，物理占用与 RSS 分开，未归属 WebKit 单列。恢复副本每份上限 64 MiB，共 64 份、正文 256 MiB，保存或用户明确放弃前不按时间淘汰。持续编辑目标 2 秒，超时提示，未提交检查点无落盘保证。会话前像超过 24 小时、已完成批次超过 7 天在下次分配时清理，未解决批次不按期淘汰。最近项目限 20 组。本地数据不是加密保险箱。

诊断导出仅允许 [六个固定字段](../contracts/diagnostics/example.json)，内存为宿主物理字节。禁用自定义字符串、路径、终端输出、模型内容、进程参数和原始标识。原始测量数据仅保留在本机临时目录，由执行者复核后清理。

## 采集方法

在合成账号执行 `make desktop-assets && bun benchmarks/runners/build.ts && cargo build --release --locked -p eddie-desktop`，仅本次构建插入采样。启动 `target/release/eddie-desktop`，按固定场景切换、输入、检索、回放终端。Ctrl Shift M 查看匿名数组，另存到临时文件后用 `python3 benchmarks/runners/sample.py --summary 文件` 汇总。首编辑从页面导航起算，双帧仅为显示代理，需结合 T105 进程启动计时、真实文字与光标核验才可评价 PF-1。搜索需复核正确性。超时和失焦记录失败。执行 `make desktop-assets` 恢复无探针构建。

`CARGO_TARGET_DIR="$PWD/target" cargo build --locked --manifest-path benchmarks/desktop/Cargo.toml --bin usage` 后对授权实例执行 `python3 benchmarks/runners/sample.py --pid 数字 --seconds 360`。每秒采样，按 PID 与启动标识核对关闭前后租约、子进程消失及空闲时限。系统代管 WebKit 无法可靠归因，未计入时整树指标保持未验。
