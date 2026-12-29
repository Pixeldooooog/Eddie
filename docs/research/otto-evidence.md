# Otto 操作证据

状态：部分完成，桌面未验　　最后更新：2026-12-29

[桌面步骤](../../tests/live/otto/README.md) · [权限契约](../specs/otto.md)

- `cargo test --locked -p eddie-core --test otto-gate` 三组测试通过。未知工具、内部路径、脚本诱导、取消与超时均拒绝。
- `cargo test --locked -p eddie-host --lib` 覆盖本地中文意图、当前进程物理内存、忙碌服务拒绝资源释放与在途任务显式取消。首次实现错误地禁止显式取消，拆分停止路径后回归通过。设置事务另运行 `cargo test --locked -p eddie-host --test settings`。
- `python3 apps/otto-host/prepare.py` 验证锁定发布包，在临时目录仅安装冻结依赖。实测 `bun apps/otto-host/verify.mjs` 使用合成 fetch 响应，验证工具白名单、问题与单个建议。未调用真实模型。
- 未验证实际焦点、断网桌面、布局与撤销后的可见结果。最近项目仅按名称过滤。资源页未归集系统 WebView 与孙进程，不能作为整树达标证据。语言检查使用当前文档，展示根信任、连接状态和当前标签最近一次服务失败的脱敏说明。切换语言会清除记录，索引进度显示未知。
