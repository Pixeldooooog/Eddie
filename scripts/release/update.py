"""Offline, explicit same-volume replacement of already verified distribution apps.

No fetching, app launch, code signing or data migration. Both bundles must have
a stapled ticket and the trusted team ID supplied out of band.
"""
from pathlib import Path
import argparse
import subprocess
from exchange import exchange
from manifest import verify, version


def order(current, candidate, rollback):
    before,after=version(current),version(candidate)
    if before==after or (before>after)!=rollback:
        raise ValueError("Unexpected update direction or equal version")


def replace(installed,candidate,team,rollback):
    before=verify(installed,team)
    after=verify(candidate,team)
    order(before,after,rollback)
    # Do not close windows or kill processes on behalf of the user.
    if subprocess.run(['/usr/bin/pgrep','-x','Eddie'],stdout=subprocess.DEVNULL).returncode!=1:
        raise RuntimeError("Close Eddie before installing an update")
    exchange(candidate,installed)
    try:
        if verify(installed,team)!=after:
            raise ValueError("Unexpected version after exchange")
    except Exception:
        exchange(candidate,installed)
        raise
    print("Verified",after,"Previous version retained in the staging directory")


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('installed',type=Path)
    parser.add_argument('candidate',type=Path)
    parser.add_argument('--team',required=True)
    parser.add_argument('--rollback',action='store_true')
    args=parser.parse_args()
    replace(args.installed,args.candidate,args.team,args.rollback)
