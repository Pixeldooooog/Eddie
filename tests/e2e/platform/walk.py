"""Print a keyboard and accessibility protocol. Only --fixture creates files."""
import argparse
from pathlib import Path
import tempfile

parser=argparse.ArgumentParser()
parser.add_argument('--fixture',action='store_true')
options=parser.parse_args()
if options.fixture:
    root=Path(tempfile.mkdtemp(prefix='eddie-platform-'))
    for name in ['左侧','右侧']:
        folder=root/name
        folder.mkdir()
        (folder/'Entry.ts').write_text('const 名称 = "合成文件"\n')
    try:
        with (root/'左侧/entry.ts').open('x') as f:
            f.write('case-sensitive')
        print('case sensitive')
    except FileExistsError:
        print('case insensitive')
    print(root)

for n,step in enumerate([
 'Finder 用其他方式打开 Entry.ts 和目录，核对只读、文件名、同名根与当前脏窗口保留。',
 '⌘O 选择合成根。大小写敏感卷分辨 Entry.ts 与 entry.ts。非敏感卷不得误写同名文件。',
 '仅键盘用 F6、Shift F6、方向键、回车、⌘P、⌘L 和 ⇧⌘P 走 A06、A07、A11、A15，检查取消与焦点回退。',
 '在中文输入法下输入订单，空格选词、回车确认、Esc 取消。终端候选确认不应送出命令。对照选区、撤销与分屏。',
 '⌘= 连按至 200%，⌘- 至 70%，⌘0 复原。560 点窄窗与全屏、深浅色下检查目录、同名路径、焦点和确认按钮。',
 '在 ⇧⌘P 搜索读屏，分别开启当前终端、助手读屏支持，切换面板检查互不影响。用 VoiceOver 重走上述操作，核对标题、树层级、选区、目标助手、风险、错误与读回。分别记录 CLI 自身限制。',
 '未保存时 ⌘Q，先取消再另存；运行终端任务时核对退出提示与子进程清理。'
],1):
    print(n, '未验', step)
