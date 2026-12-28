"""Fetch only the pinned native PDFium runtime and its notices, no Python runtime."""
from pathlib import Path
import hashlib
import io
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = "5.13.0"
WHEELS = {
    "aarch64-apple-darwin": (
        "08/99/1fe58428b69d2722dcbcfaa08ce71834a332c5b518fd58874bcef936b823",
        "macosx_13_0_arm64", "da5c7b74eebf40b5c1fbe1de01aa1edc8827a79fb1efd999616bc20dcaf77ba4",
    ),
    "x86_64-apple-darwin": (
        "9f/41/06e26da88a4f5b4ed289325868717a186020661b7b221aa6df622711d31b",
        "macosx_13_0_x86_64", "2abedfb5c70992b19c780ed58d7f7b929e8ce8ee52c9140158f44317c90ec6c7",
    ),
    "x86_64-pc-windows-msvc": (
        "5d/99/a37b6b902457569468ed5908c94e56cb6c4032541f02cf89f723d42a9148",
        "win_amd64", "47dcca2a8d507b5fd24f94c3c9d48fb379430f097bc20f01beff6c963ffbcedb",
    ),
}


def install(target):
    directory, tag, digest = WHEELS[target]
    name = f"pypdfium2-{VERSION}-py3-none-{tag}.whl"
    dest = ROOT / "artifacts" / "pdfium" / target
    notices = dest / "licenses"
    notices.mkdir(exist_ok=True, parents=True)
    archive = dest / name
    data = archive.read_bytes() if archive.exists() else b""
    if hashlib.sha256(data).hexdigest() != digest:
        url = f"https://files.pythonhosted.org/packages/{directory}/{name}"
        data = subprocess.check_output([
            "curl.exe" if sys.platform == "win32" else "curl",
            "--proto", "=https", "--proto-redir", "=https", "-fsSL",
            "--connect-timeout", "25", "--max-time", "180", "--retry", "4", url,
        ])
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"Unexpected SHA-256 for {name}")
        archive.write_bytes(data)
    lib = "pdfium.dll" if "windows" in target else "libpdfium.dylib"
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        (dest / lib).write_bytes(z.read("pypdfium2_raw/" + lib))
        for member in z.namelist():
            if "/BUILD_LICENSES/" in member and not member.endswith("/"):
                (notices / Path(member).name).write_bytes(z.read(member))
    if not (notices / "pdfium.txt").is_file():
        raise RuntimeError("Missing PDFium license")
    print(target, lib, (dest / lib).stat().st_size, "bytes", flush=True)


if __name__ == "__main__":
    for host in sys.argv[1:] or WHEELS:
        install(host)
