"""Prepare the optional Otto adapter from a verified release, outside workspaces."""
import hashlib
import json
from pathlib import Path
import shutil
import sys
import subprocess
import tempfile

here = Path(__file__).resolve().parent
root = here.parents[1]
lock = json.loads((root / 'otto.lock.json').read_text())
archive = root / '.otto' / lock['asset']
if not archive.is_file():
    raise SystemExit('Place the pinned release archive at .otto/' + lock['asset'])
content = archive.read_bytes()
if hashlib.sha256(content).hexdigest() != lock['sha256']:
    raise SystemExit('Otto release checksum mismatch')
with tempfile.TemporaryDirectory() as d:
    temp = Path(d)
    (temp / 'otto.tgz').write_bytes(content)
    (temp / 'package.json').write_text(json.dumps({
        'name': 'eddie-otto-host', 'private': True,
        'dependencies': {'@pixeldooooog/otto-core': 'file:./otto.tgz'}
    }))
    shutil.copy(here / 'bun.lock', temp)
    shutil.copy(here / 'host.mjs', temp)
    def bun(*args):
        subprocess.run(['bun', *args], cwd=temp, check=True)
    bun('install', '--ignore-scripts', '--frozen-lockfile')
    bun('build', 'host.mjs', '--target=bun', '--packages=bundle', '--outfile=adapter.mjs')
    output = root / '.otto' / 'adapter.mjs'
    data = (temp / 'adapter.mjs').read_bytes()
    sys.path.insert(0,str(root/'scripts/release'))
    from licenses import javascript
    notices=javascript(temp.resolve(),temp.resolve(),'otto')
    output.with_name('licenses.json').write_text(json.dumps(notices,ensure_ascii=False))
    output.write_bytes(data)
    digest = hashlib.sha256()
    for file in [root / 'otto.lock.json', here / 'bun.lock', here / 'host.mjs', output]:
        digest.update(file.read_bytes())
    output.with_suffix('.sha256').write_text(digest.hexdigest())
