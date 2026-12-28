"""Create a self-contained ZIP and a current-user NSIS installer for Windows."""
from pathlib import Path
import hashlib
import os
import shutil
import struct
import subprocess
import tempfile
import tomllib
import zipfile
import notices

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"
APP = "InkPage PDF.exe"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
DIST = Path(os.environ.get("INKPAGE_WIN_DIR", ROOT / "release")).resolve()
PREFIX = f"InkPage-PDF-{VERSION}-win-x64"


def x64(path):
    data = path.read_bytes()
    assert data[:2] == b"MZ"
    start, = struct.unpack_from("<I", data, 60)
    if data[start:start + 6] != b"PE\0\0\x64\x86" or b"INKPAGE_QA_DIR" in data:
        raise RuntimeError(f"Not a release x64 binary: {path}")


def removal(file_list, name):
    # Enumerate individual package files. A recursive directory deletion would
    # also delete documents the user might have saved in the install directory.
    dirs = set()
    commands = []
    for p in file_list:
        if p.is_absolute() or ".." in p.parts or any(c in str(p) for c in '$"\r\n'):
            raise ValueError(p)
        commands.append(f'Delete "$INSTDIR\\{p}"')
        dirs.update(parent for parent in p.parents if parent.parts)
    for d in sorted(dirs, key=lambda p: (-len(p.parts), str(p))):
        commands.append(f'RMDir "$INSTDIR\\{d}"')
    name.write_text("\n".join(commands) + "\n", encoding="utf-8-sig")


def build():
    nsis = shutil.which("makensis") or os.path.join(
        os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)"), "NSIS", "makensis.exe")
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    subprocess.run(["cargo", "build", "--locked", "--release"], check=True, cwd=ROOT)
    out = target / "release"
    DIST.mkdir(exist_ok=True, parents=True)
    dest = DIST / "win-x64"
    if dest.exists():
        raise FileExistsError("Use a fresh INKPAGE_WIN_DIR")
    with tempfile.TemporaryDirectory(dir=DIST) as scratch:
        scratch = Path(scratch)
        folder = scratch / "payload"
        res = folder / "Resources"
        res.mkdir(parents=True)
        shutil.copyfile(out / "inkpage.exe", folder / APP)
        for name in ["pdfium.dll", "NotoSansSC-Regular.ttf", "icon-small.png",
                     "sample.pdf", "sample-preview.png"]:
            shutil.copyfile(out / "Resources" / name, res / name)
        x64(folder / APP)
        x64(res / "pdfium.dll")
        notices.collect(res / "Licenses", [TARGET])
        files = sorted(p.relative_to(folder) for p in folder.rglob("*") if p.is_file())
        removal(files, scratch / "remove.nsh")
        old = (ROOT / "scripts/windows-legacy-files.txt").read_text().splitlines()
        removal([Path(s) for s in old], scratch / "legacy.nsh")
        shutil.copyfile(ROOT / "assets/icon.ico", scratch / "icon.ico")
        script = (ROOT / "scripts/windows.nsi").read_text(encoding="utf-8")
        (scratch / "setup.nsi").write_text(script, encoding="utf-8-sig")
        installed_kib = (sum((folder / rel).stat().st_size for rel in files) + 1023) // 1024
        subprocess.run([nsis, "/V3", f"/DVERSION={VERSION}",
                        f"/DINSTALLED_KIB={installed_kib}", "setup.nsi"], check=True, cwd=scratch)
        setup = scratch / (PREFIX + "-setup.exe")
        archive = scratch / "portable.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for rel in files:
                z.write(folder / rel, rel.as_posix())
        with zipfile.ZipFile(archive) as z:
            for rel in files:
                if z.read(rel.as_posix()) != (folder / rel).read_bytes():
                    raise RuntimeError(f"ZIP mismatch: {rel}")
        for path, suffix in [(setup, "-setup.exe"), (archive, ".zip")]:
            name = PREFIX + suffix
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            print(name, path.stat().st_size, digest)
            path.replace(DIST / name)
        folder.rename(dest)


if __name__ == "__main__":
    build()
