"""Package a local, ad-hoc signed Eddie.app without credentials or upload steps."""
from __future__ import annotations

import json
import manifest
from exchange import exchange
import os
import plistlib
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()


def run(*args):
    subprocess.run(args, check=True, cwd=ROOT)


def info(internal=True):
    package = json.loads((ROOT / "package.json").read_text())
    tauri = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text())
    return {
        "CFBundleIdentifier": tauri["identifier"],
        "CFBundleName": tauri["productName"],
        "CFBundleDisplayName": tauri["productName"],
        "CFBundleShortVersionString": package["version"],
        "CFBundleVersion": package["version"],
        "CFBundlePackageType": "APPL",
        "CFBundleExecutable": "Eddie",
        "CFBundleIconFile": "Eddie.icns",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleDevelopmentRegion": "zh_CN",
        "LSMinimumSystemVersion": manifest.POLICY["minimum"],
        "CFBundleDocumentTypes": [{
            "CFBundleTypeName": "Text and source files",
            "CFBundleTypeRole": "Editor",
            "LSHandlerRank": "Alternate",
            "LSItemContentTypes": ["public.text","public.source-code","public.json","public.xml","public.folder"],
        }],
        "NSHighResolutionCapable": True,
        "EddieInternal": internal,
    }


def populate(app: Path, identity=None):
    contents = app / "Contents"
    binary = contents / "MacOS/Eddie"
    resources = contents / "Resources"
    binary.parent.mkdir(parents=True)
    resources.mkdir()
    shutil.copyfile(TARGET / "release/eddie-desktop", binary)
    binary.chmod(0o755)
    package=info(identity is None)
    otto=(ROOT/'.otto/adapter.mjs').is_file()
    if identity and otto:
        raise ValueError("Private adapter excluded from distribution candidates")
    (contents / "Info.plist").write_bytes(plistlib.dumps(package))
    manifest.write(resources,package['CFBundleVersion'],otto,'distribution' if identity else 'internal')
    png = (ROOT / "apps/desktop/dist/icon.png").read_bytes()
    if png[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", png[16:24]) != (256, 256):
        raise ValueError("Expected the 256 px Eddie application mark")
    image = struct.pack(">4sI", b"ic08", 8 + len(png)) + png
    (resources / "Eddie.icns").write_bytes(struct.pack(">4sI", b"icns", len(image) + 8) + image)
    run("/usr/bin/plutil", "-lint", contents / "Info.plist")
    if identity:
        if not identity.startswith("Developer ID Application: "):
            raise ValueError("Developer ID Application identity required")
        run("/usr/bin/codesign","--force","--options","runtime","--timestamp","--sign",identity,app)
    else:
        run("/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", app)
    result=subprocess.check_output([binary,"--check-assets"],text=True)
    expected="Eddie "+package['CFBundleVersion']+" otto="+str(otto).lower()
    if expected not in result.splitlines():
        raise ValueError("Binary does not match this version or Otto selection")
    print(result.strip())
    run("/usr/bin/codesign", "--verify", "--strict", "--verbose=2", app)


def install(build: Path, destination: Path):
    # Replace only the previous, generated internal build. Keep it intact on failure.
    if destination.is_symlink():
        raise ValueError("Refusing to overwrite a linked app")
    if destination.exists():
        metadata = plistlib.loads((destination / "Contents/Info.plist").read_bytes())
        if (metadata.get("CFBundleIdentifier") != info()["CFBundleIdentifier"]
                or metadata.get("EddieInternal") is not True):
            raise ValueError("Unexpected application in output directory")
        exchange(build,destination)
    else:
        build.rename(destination)


def main():
    out = TARGET / "internal"
    out.mkdir(exist_ok=True)
    if out.is_symlink():
        raise ValueError("Expected a local build directory")
    dest = out / "Eddie.app"
    with tempfile.TemporaryDirectory(dir=out) as temporary:
        app = Path(temporary) / dest.name
        populate(app)
        manifest.verify(app)
        archive=Path(temporary)/"Eddie-local-arm64.zip"
        run("/usr/bin/ditto","-c","-k","--keepParent","--norsrc",app,archive)
        check=Path(temporary)/"extracted"
        run("/usr/bin/ditto","-x","-k",archive,check)
        manifest.verify(check/"Eddie.app")
        install(app, dest)
        archive.replace(out/archive.name)
        (out/"SHA256SUMS").write_text(manifest.digest(out/archive.name)+"  "+archive.name+"\n")
    print("Local application:", dest)


if __name__ == "__main__":
    main()
