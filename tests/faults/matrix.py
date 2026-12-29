"""Run independently so one failure doesn't hide the other fault classes."""
import subprocess
import sys

cases = {
    'disk-full-permission-delete': ['--test','save'],
    'crash-during-checkpoint': ['--test','recovery'],
    'change-journal-power-cut': ['--test','changes-flow'],
    'watch-gap': ['--test','tree'],
    'pty-backpressure-adapter-crash': ['--test','terminal-debug'],
    'service-cancel': ['--lib','lsp::tests'],
}
failed = []
for case, args in cases.items():
    try:
        code = subprocess.run(['cargo','test','-q','--locked','--offline','-p','eddie-host',*args],timeout=180).returncode
    except subprocess.TimeoutExpired:
        code = 124
    print(case,code,flush=True)
    if code:
        failed.append(case)
print('UNVERIFIED physical sleep/wake, physical power loss, system memory pressure')
sys.exit(bool(failed))
