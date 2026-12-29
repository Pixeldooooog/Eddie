"""Collect installed dependencies and upstream notices without absolute paths."""
import json
import subprocess
from pathlib import Path


def entry(folder,kind,name,version,license_id):
    if not isinstance(license_id,str) or not license_id.strip():
        raise ValueError("Missing license for "+name)
    notices=[]
    for f in sorted(folder.iterdir()):
        if (f.name.upper().startswith(('LICENSE','NOTICE','COPYING','LICENCE'))
                and not f.is_symlink() and f.is_file() and f.stat().st_size<512000):
            notices.append(f.read_text(errors='replace'))
    return dict(kind=kind,name=name,version=version,license=license_id,notices=notices)


def javascript(base, manifest, kind):
    todo=[(manifest,json.loads((manifest/'package.json').read_text()))]
    seen=set()
    rows=[]
    while todo:
        current,pkg=todo.pop()
        for dep in sorted(pkg.get('dependencies',{})):
            folder=None
            for parent in [current,*current.parents]:
                if parent!=base and base not in parent.parents:
                    break
                path=parent/'node_modules'/dep
                if (path/'package.json').is_file():
                    folder=path.resolve()
                    break
            if folder is None or base not in folder.parents:
                raise ValueError("Missing or external dependency "+dep)
            if folder in seen:
                continue
            seen.add(folder)
            data=json.loads((folder/'package.json').read_text())
            rows.append(entry(folder,kind,data['name'],data['version'],data.get('license')))
            todo.append((folder,data))
    return rows


def collect(root,otto):
    metadata=json.loads(subprocess.check_output(['cargo','metadata','--format-version','1',
        '--offline','--locked','--filter-platform','aarch64-apple-darwin'],cwd=root))
    rows=[entry(Path(p['manifest_path']).parent,'cargo',p['name'],p['version'],p.get('license'))
          for p in metadata['packages'] if p['source']]
    rows.extend(javascript(root,root/'apps/desktop','browser'))
    if otto:
        rows.extend(json.loads((root/'.otto/licenses.json').read_text()))
    return sorted(rows,key=lambda r:(r['kind'],r['name'],r['version']))
