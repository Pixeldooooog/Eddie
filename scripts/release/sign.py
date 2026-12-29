"""Run only in a separately authorized signing environment. Never uploads."""
import argparse
from pathlib import Path
from internal import populate

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--identity',required=True)
    parser.add_argument('--directory',required=True,type=Path)
    args=parser.parse_args()
    args.directory.mkdir(exist_ok=False)
    populate(args.directory/'Eddie.app',args.identity)
    print('Signed candidate only. Not notarized or published.')
