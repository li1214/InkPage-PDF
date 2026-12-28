"""Collect the exact Rust dependency notices for a platform, from Cargo.lock."""
from collections import defaultdict
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def cargo(*args):
    return subprocess.check_output(["cargo", *args], cwd=ROOT, text=True, encoding="utf-8")


def licenses(package):
    base = Path(package["manifest_path"]).parent
    files = [p for p in base.iterdir() if p.is_file() and
             p.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE"))]
    rust = ROOT / "licenses" / "rust"
    repo = (package["repository"] or "").lower()
    if package["name"] == "epaint_default_fonts":
        files.extend((base / "fonts").glob("*.txt"))
    if "github.com/emilk/egui" in repo:
        files.append(rust / "egui.txt")
    elif repo.endswith("/accesskit"):
        files.append(rust / "accesskit.txt")
    elif repo.endswith("/profiling"):
        files.append(rust / "profiling.txt")
    elif repo.endswith("/objc2"):
        files.extend([rust / "objc-old.txt", rust / "objc-new.md"])
    elif package["name"] == "atomig-macro":
        files.append(rust / "atomig.txt")
    elif package["name"] == "clipboard-win":
        files.append(rust / "clipboard-win.txt")
    elif package["name"] == "dispatch":
        # Both SSheldon crates declare MIT. Include the author's MIT text.
        files.append(rust / "objc-old.txt")
    return sorted(set(files))


def collect(dest, targets):
    dest.mkdir(parents=True, exist_ok=True)
    for name in ["LICENSE", "THIRD_PARTY_NOTICES.md"]:
        shutil.copyfile(ROOT / name, dest / name)
    for name in ["NotoSansSC-OFL.txt", "ShizukuIchi-pdf-editor.txt"]:
        shutil.copyfile(ROOT / "licenses" / name, dest / name)
    archives = {}
    for target in targets:
        pdfium = ROOT / "artifacts" / "pdfium" / target / "licenses"
        for path in pdfium.iterdir():
            data = path.read_bytes()
            if data in archives:
                continue
            filename = path.name
            if filename in archives.values():
                filename = target + "-" + filename
            archives[data] = filename
    (dest / "pdfium").mkdir(exist_ok=True)
    for data, name in archives.items():
        (dest / "pdfium" / name).write_bytes(data)

    inventory = {}
    for target in targets:
        tree = cargo("tree", "--locked", "--target", target, "--edges", "normal,build",
                     "--prefix", "none", "--format", "{p}")
        used = {" ".join(line.split()[:2]) for line in tree.splitlines()}
        packages = json.loads(cargo("metadata", "--locked", "--format-version=1",
                                    "--filter-platform", target))["packages"]
        for pkg in packages:
            name = f"{pkg['name']} v{pkg['version']}"
            if name in used and pkg["source"]:
                inventory[name] = pkg

    texts = defaultdict(list)
    lines = ["InkPage PDF — Rust components and upstream notices", ""]
    for name, pkg in sorted(inventory.items()):
        link = f"https://crates.io/crates/{pkg['name']}/{pkg['version']}"
        authors = ", ".join(pkg["authors"])
        lines.append(f"{name}  |  {pkg['license']}  |  {link}")
        if authors:
            lines.append("   " + authors)
        files = licenses(pkg)
        if not files:
            raise RuntimeError(f"Missing bundled notice for {name} — {pkg['repository']}")
        for path in files:
            body = path.read_text(encoding="utf-8", errors="replace").strip()
            if body and name not in texts[body]:
                texts[body].append(name)
    for body, names in texts.items():
        lines.extend(["", "=" * 70, ", ".join(names), "", body])
    assert len(inventory) > 90 and any(k.startswith("eframe ") for k in inventory)
    (dest / "Rust.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("Collected", len(inventory), "locked Rust packages and", len(archives), "PDFium notices")


if __name__ == "__main__":
    import sys
    collect(Path(sys.argv[1]), sys.argv[2:])
