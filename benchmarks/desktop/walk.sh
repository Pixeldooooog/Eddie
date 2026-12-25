#!/bin/sh
# Use only the measured binary and the checked S0/S1/S2/S4 fixtures.
set -eu
umask 077
here=$(cd "$(dirname "$0")" && pwd)
root=${1:?Expected path to generated fixtures}
out=${2:?Expected fresh result directory}
test -f "$root/manifest.json"
test -x "$here/target/measure/eddie-desktop-probe"
mkdir "$out"
run_sample() {
  printf '\n%s\n' "$2"
  # Keep typed text, system logs and actual file paths out of evidence.
  EDDIE_SAMPLE_DIR="$root/$1" "$here/target/measure/eddie-desktop-probe" |
    awk '/^EDDIE_PROBE / { sub(/^EDDIE_PROBE /,""); print; fflush() }' > "$out/$1.jsonl"
  if ! grep -q '"kind":"ready"' "$out/$1.jsonl"; then
    printf '%s\n' "$1 未收到就绪事件。请反馈窗口中看到的提示。"
    exit 1
  fi
  printf '%s 已就绪，收到 %s 次按键提交记录。\n' "$1" "$(grep -c '"kind":"key"' "$out/$1.jsonl" || :)"
}
run_sample S1 'S1 · 先在英文输入法按 x、退格，交替 50 对（共 100 键，勿长按）。再分屏，左右滚到不同行，在左窗输入「订单」，取消下一组候选，再输入「确认」。撤销、重做、切换焦点、缩放。观察候选、文字、滚动与撤销。完成后按 ⌘Q。'
run_sample S2 'S2 · 保持首个标签，用同一英文输入法按 x、退格，交替 50 对。试切换五个标签。完成后按 ⌘Q。'
run_sample S4 'S4 · 横滚 long.json，检查末尾 EDDIE_JSON_END 和回到开头。再点 long.json 并立即取消或切 S1/main.go，确认无旧画面覆盖。检查 events.log 首尾（event=819200）、二进制与无效编码的只读显示。完成后按 ⌘Q。'
printf '%s\n' '请反馈 D1 输入与分屏、D2 长行与取消，有无异常及未测项。'
