"""Sample a known synthetic test instance only. Output numeric evidence, never argv."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import time


def distribution(rows):
    ok = sorted(x for x in rows if type(x) in (int, float) and math.isfinite(x) and x >= 0)
    def rank(p):
        return ok[math.ceil(len(ok) * p) - 1] if ok else None
    return dict(n=len(rows), failed=len(rows)-len(ok), median=rank(.5), p95=rank(.95), peak=rank(1))


def collect(pid, seconds):
    exe = Path(__file__).resolve().parents[2] / 'target/debug/usage'
    baseline = None
    start = time.monotonic()
    for i in range(seconds):
        time.sleep(max(0, start+i-time.monotonic()))
        try:
            data = json.loads(subprocess.check_output([exe, str(pid)],timeout=3))
            host = next(r for r in data['rows'] if r['role']=='host')
            if baseline and host['startTicks'] != baseline:
                raise SystemExit('PID reused')
            baseline = host['startTicks']
            data['rows'] = [r for r in data['rows'] if r['role']!='unattributed-webkit']
            data['systemWebKit'] = 'unassigned'
        except (subprocess.SubprocessError,StopIteration,ValueError):
            data = {'failure':'sample-unavailable'}
        print(json.dumps({'elapsed': time.monotonic()-start, **data}),flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--pid',type=int)
    parser.add_argument('--seconds',type=int,default=90,choices=range(1,28802),metavar='1..28801')
    parser.add_argument('--summary',type=Path)
    args=parser.parse_args()
    if args.summary:
        values=json.loads(args.summary.read_text())['measurements']
        for key in ['input','switch','search','navigationToEdit','terminalWrite','inputFrameProxy','switchFrameProxy','searchFrameProxy']:
            print(key,distribution(values.get(key,[])))
    elif args.pid and args.pid>1:
        collect(args.pid,args.seconds)
    else:
        parser.error('provide --pid for a synthetic instance or --summary')
