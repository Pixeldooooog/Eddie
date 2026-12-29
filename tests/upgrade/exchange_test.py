"""Use two generated app directories, never /Applications or real Eddie data."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'scripts/release'))
from exchange import exchange


def paths(root):
    return [root/slot/'Eddie.app' for slot in ['staged','installed']]


class Upgrade(unittest.TestCase):
    def test_swap_interruption_and_uninstall(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            new,old=paths(root)
            for app,version in [(new,'new'),(old,'old')]:
                app.mkdir(parents=True)
                (app/'marker').write_text(version)
            data=root/'private'
            data.mkdir()
            (data/'settings.json').write_text('{"version":1,"editor.fontSize":14}')
            shutil.copytree(data,root/'copy')
            for stage,expected in [('before','old'),('after','new')]:
                proc=subprocess.run([sys.executable,__file__,d,stage],check=False)
                self.assertEqual(proc.returncode,79)
                self.assertEqual((old/'marker').read_text(),expected)
            exchange(new,old)
            self.assertEqual((old/'marker').read_text(),'old')
            shutil.rmtree(old)
            self.assertEqual((data/'settings.json').read_bytes(),(root/'copy/settings.json').read_bytes())

    def test_refuse_symlink(self):
        with tempfile.TemporaryDirectory() as d:
            new,old=paths(Path(d))
            old.mkdir(parents=True)
            new.parent.mkdir()
            new.symlink_to(old)
            with self.assertRaises(ValueError):
                exchange(new,old)


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[2] in ('before','after'):
        if sys.argv[2]=='after':
            exchange(*paths(Path(sys.argv[1])))
        os._exit(79)
    unittest.main()
