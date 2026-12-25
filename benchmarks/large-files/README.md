# S4 大文件宿主诊断

使用[固定语料](../scenarios.md)的全量生成目录。S4 与 S1 同级。只在合成目录执行。

```sh
cargo run --offline --release --locked -p eddie-host --example large-measure -- "$SAMPLES/S4" > "$TMPDIR/eddie-s4.json"
python3 benchmarks/large-files/report.py "$TMPDIR/eddie-s4.json"
```

预热 5 轮后记录 100 轮，报中位、p95、最大值，单位微秒。RSS 为 macOS 本进程从启动至该点的历史峰值，不能用于判定整树物理内存或 PF-7。T408 基线只检查大小与编码分流、切回 S1、撤销工作区后拒绝旧请求。T409 增测日志首尾、819,200 行渐进定位、JSON 尾标记和分段间撤权。界面首屏、切回和取消按 D2 人工操作，单独记录。
