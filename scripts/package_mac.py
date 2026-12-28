"""Build an ad-hoc signed macOS universal app and verify the two archives."""
from __future__ import annotations

import hashlib
import os
import plistlib
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
import notices

ROOT = Path(__file__).resolve().parents[1]
APP = "InkPage PDF"
BUNDLE = APP + ".app"
IDENTIFIER = "io.github.li1214.inkpagepdf"
PROJECT = IDENTIFIER + ".project"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
DIST = Path(os.environ.get("INKPAGE_MAC_DIR", ROOT / "release")).resolve()
PREFIX = "InkPage-PDF-" + VERSION + "-mac-universal"
TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin")


def run(*cmd):
    subprocess.run(cmd, cwd=ROOT, check=True)


def info():
    project_type = {
        "UTTypeIdentifier": PROJECT,
        "UTTypeDescription": "InkPage Project",
        "UTTypeConformsTo": ["public.data"],
        "UTTypeTagSpecification": {"public.filename-extension": ["inkpage"]},
    }
    types = []
    for ext, title, rank, uti in [
        ("pdf", "PDF Document", "Alternate", "com.adobe.pdf"),
        ("inkpage", "InkPage Project", "Owner", PROJECT),
    ]:
        types.append({
            "CFBundleTypeName": title, "CFBundleTypeRole": "Editor",
            "LSHandlerRank": rank, "LSItemContentTypes": [uti],
            "CFBundleTypeExtensions": [ext], "CFBundleTypeIconFile": "icon.icns",
        })
    return {
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": APP, "CFBundleDisplayName": APP, "CFBundleExecutable": APP,
        "CFBundleIdentifier": IDENTIFIER, "CFBundlePackageType": "APPL",
        "CFBundleIconFile": "icon.icns", "CFBundleVersion": VERSION,
        "CFBundleShortVersionString": VERSION,
        "CFBundleDevelopmentRegion": "zh_CN",
        "CFBundleLocalizations": ["zh_CN", "en"],
        "CFBundleDocumentTypes": types, "UTExportedTypeDeclarations": [project_type],
        "LSMinimumSystemVersion": "13.0",
        "LSApplicationCategoryType": "public.app-category.productivity",
        "NSHighResolutionCapable": True,
        "NSSupportsAutomaticGraphicsSwitching": True,
        "NSHumanReadableCopyright": "Copyright © 2026 li1214",
        "NSPrincipalClass": "NSApplication",
    }


def build():
    os.environ["MACOSX_DEPLOYMENT_TARGET"] = "13.0"
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    outputs = [target_dir / name / "release" for name in TARGETS]
    for target in TARGETS:
        run("cargo", "build", "--locked", "--release", "--target", target)
    dest = DIST / "mac-universal"
    dest.mkdir(parents=True, exist_ok=True)
    if (dest / BUNDLE).exists():
        raise FileExistsError("Use a fresh INKPAGE_MAC_DIR. Existing apps are never overwritten.")
    with tempfile.TemporaryDirectory(prefix=".inkpage-", dir=DIST) as tmp:
        tmp = Path(tmp)
        root = tmp / "volume"
        bundle = root / BUNDLE
        contents = bundle / "Contents"
        res = contents / "Resources"
        frameworks = contents / "Frameworks"
        exe = contents / "MacOS" / APP
        for d in (res, frameworks, exe.parent):
            d.mkdir(parents=True)
        (contents / "Info.plist").write_bytes(plistlib.dumps(info()))
        for asset in ["NotoSansSC-Regular.ttf", "icon.icns", "icon-small.png",
                      "sample.pdf", "sample-preview.png"]:
            shutil.copyfile(ROOT / "assets" / asset, res / asset)
        notices.collect(res / "Licenses", TARGETS)
        library = frameworks / "libpdfium.dylib"
        for rel, out in [("inkpage", exe), ("Resources/libpdfium.dylib", library)]:
            run("lipo", "-create", *(path / rel for path in outputs), "-output", out)
            out.chmod(0o755)
            if set(subprocess.check_output(["lipo", "-archs", out], text=True).split()) != {"arm64", "x86_64"}:
                raise RuntimeError(f"Missing architecture in {out}")
        run("codesign", "--force", "--sign", "-", "--timestamp=none", library)
        run("codesign", "--force", "--sign", "-", "--timestamp=none", bundle)
        run("codesign", "--verify", "--strict", "--deep", bundle)
        (root / "Applications").symlink_to("/Applications", target_is_directory=True)
        dmg, archive = tmp / (PREFIX + ".dmg"), tmp / (PREFIX + ".zip")
        run("ditto", "-c", "-k", "--keepParent", "--norsrc", bundle, archive)
        run("hdiutil", "create", "-quiet", "-format", "UDZO", "-fs", "HFS+",
            "-volname", APP, "-srcfolder", root, dmg)
        run("hdiutil", "verify", "-quiet", dmg)
        rows = []
        for path in (dmg, archive):
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            rows.append(f"{digest}  {path.name}\n")
            print(path.name, path.stat().st_size, digest)
            path.replace(DIST / path.name)
        (DIST / "LOCAL-MAC-SHA256SUMS.txt").write_text("".join(rows), encoding="ascii")
        bundle.rename(dest / BUNDLE)


if __name__ == "__main__":
    build()
