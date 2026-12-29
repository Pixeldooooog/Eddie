"""Check Eddie bundle structure, identity and signed runtime metadata."""
import hashlib
import json
from pathlib import Path
import plistlib
import re
import subprocess

ROOT=Path(__file__).resolve().parents[2]
POLICY=json.loads((ROOT/'contracts/update/policy.json').read_text())


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def version(value):
    if not isinstance(value,str) or not re.fullmatch(r'(?:0|[1-9][0-9]{0,7})(?:\.(?:0|[1-9][0-9]{0,7})){2}',value):
        raise ValueError("Expected stable major.minor.patch")
    return tuple(map(int,value.split('.')))


def write(resources,release,otto,channel):
    from licenses import collect
    version(release)
    notices=resources/'ThirdParty.json'
    rows=collect(ROOT,otto)
    notices.write_text(json.dumps(rows,ensure_ascii=False,indent=2))
    manifest=dict(policy=POLICY,version=release,channel=channel,
                  licenses=digest(notices),packages=len(rows),
                  runtime={'webview':'system-webkit','otto':otto,
                           'optional':['git','claude','codex','language servers','debug adapters']})
    (resources/'Runtime.json').write_text(json.dumps(manifest,indent=2))


def verify(app,team=None):
    if app.is_symlink() or not app.is_dir():
        raise ValueError("Not an application directory")
    subprocess.run(['/usr/bin/codesign','--verify','--strict','--deep',app],check=True)
    contents=app/'Contents'
    resources=contents/'Resources'
    info=plistlib.loads((contents/'Info.plist').read_bytes())
    m=json.loads((resources/'Runtime.json').read_text())
    release=m['version']
    version(release)
    arch=subprocess.check_output(['/usr/bin/lipo','-archs',contents/'MacOS/Eddie'],text=True).split()
    internal=team is None
    if (m['policy']!=POLICY or m['channel']!=('internal' if internal else 'distribution')
            or info.get('EddieInternal') is not internal or info['CFBundleIdentifier']!=POLICY['identifier']
            or info['CFBundleExecutable']!='Eddie' or info['LSMinimumSystemVersion']!=POLICY['minimum']
            or info['CFBundleVersion']!=release or info['CFBundleShortVersionString']!=release
            or arch!=POLICY['architectures'] or digest(resources/'ThirdParty.json')!=m['licenses']
            or len(json.loads((resources/'ThirdParty.json').read_text()))!=m['packages']
            or m['packages']<1 or m['runtime']['webview']!='system-webkit'):
        raise ValueError("Bundle metadata mismatch")
    if not internal:
        if not re.fullmatch('[A-Z0-9]{10}',team):
            raise ValueError("Expected a trusted Developer ID team")
        requirement='anchor apple generic and identifier "'+POLICY['identifier']+'" and certificate leaf[subject.OU] = "'+team+'" and certificate leaf[field.1.2.840.113635.100.6.1.13] exists'
        subprocess.run(['/usr/bin/codesign','--verify','--strict','-R='+requirement,app],check=True)
        subprocess.run(['/usr/sbin/spctl','--assess','--type','execute',app],check=True)
        subprocess.run(['/usr/bin/xcrun','stapler','validate',app],check=True)
    return release


if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser()
    parser.add_argument('app',type=Path)
    mode=parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--team')
    mode.add_argument('--internal',action='store_true')
    args=parser.parse_args()
    print("Verified",verify(args.app,args.team))
