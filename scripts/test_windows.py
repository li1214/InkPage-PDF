"""Verify the uninstrumented, packaged Windows app in an isolated profile."""
from pathlib import Path
from ctypes import WINFUNCTYPE, WinDLL, byref, create_unicode_buffer, wintypes as win
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
u = WinDLL("user32", use_last_error=True)
Visit = WINFUNCTYPE(win.BOOL, win.HWND, win.LPARAM)
u.EnumWindows.argtypes = [Visit, win.LPARAM]
u.GetWindowThreadProcessId.argtypes = [win.HWND, win.LPDWORD]
u.IsWindowVisible.argtypes = [win.HWND]
u.GetWindowRect.argtypes = [win.HWND, win.LPRECT]
u.GetWindowTextW.argtypes = [win.HWND, win.LPWSTR, win.INT]
u.PostMessageW.argtypes = [win.HWND, win.UINT, win.WPARAM, win.LPARAM]


def windows(pid):
    result = []

    @Visit
    def visit(hwnd, unused):
        owner = win.DWORD()
        u.GetWindowThreadProcessId(hwnd, byref(owner))
        if owner.value == pid and u.IsWindowVisible(hwnd):
            box = win.RECT()
            title = create_unicode_buffer(1024)
            u.GetWindowTextW(hwnd, title, len(title))
            if u.GetWindowRect(hwnd, byref(box)):
                result.append((hwnd, title.value, box.right - box.left, box.bottom - box.top))
        return True

    u.EnumWindows(visit, 0)
    return result


def wait_for(process, recent, doc):
    start = time.monotonic()
    while time.monotonic() - start < 40:
        assert process.poll() is None, f"App exited early: {process.returncode}"
        rows = windows(process.pid)
        for hwnd, title, width, height in rows:
            if "InkPage PDF" in title and width > 700 and height > 420 and recent.is_file():
                first = json.loads(recent.read_text(encoding="utf-8"))[0]
                if Path(first["path"]).samefile(doc):
                    print(f"PASS  {doc.name} accepted by pid={process.pid} {width}x{height} "
                          f"in {time.monotonic() - start:.2f} s", flush=True)
                    return hwnd
        time.sleep(0.08)
    raise TimeoutError(f"Did not open {doc.name}: {windows(process.pid)}")


def inventory(folder):
    return {p.relative_to(folder): p.read_bytes() for p in folder.rglob("*")
            if p.is_file() and p.name != "Uninstall InkPage PDF.exe"}


def verify(exe):
    assert os.environ.get("GITHUB_ACTIONS") == "true" and os.environ["RUNNER_OS"] == "Windows"
    actual = inventory(exe.parent)
    if os.environ.get("INKPAGE_UPGRADE_FIXTURES") == "1":
        assert actual.pop(Path("keep my file.pdf")) == (ROOT / "assets/sample.pdf").read_bytes()
        project = next((ROOT / "test-results/desktop").glob("editor-*/报价修订.inkpage"))
        assert actual.pop(Path("resources/保留 文件.inkpage")) == project.read_bytes()
    assert actual == inventory(ROOT / "release/win-x64")
    assert not (exe.parent / "Resources/app.asar").exists()
    with tempfile.TemporaryDirectory(prefix="InkPage Win ") as root:
        data = Path(root) / "演示 文档"
        data.mkdir()
        pdf = data / "中文 报价单.pdf"
        project = data / "继续编辑.inkpage"
        shutil.copyfile(ROOT / "assets/sample.pdf", pdf)
        shutil.copyfile(next((ROOT / "test-results/desktop").glob("editor-*/报价修订.inkpage")), project)
        env = dict(os.environ, APPDATA=root)
        recent = Path(root) / "InkPage PDF/recent-files.json"
        process = subprocess.Popen([exe, pdf], cwd=data, env=env)
        try:
            wait_for(process, recent, pdf)
            second = subprocess.run([exe, project], cwd=data, env=env, timeout=20)
            assert second.returncode == 0
            hwnd = wait_for(process, recent, project)
            assert u.PostMessageW(hwnd, 0x10, 0, 0)  # WM_CLOSE on the verified test window only
            assert process.wait(timeout=30) == 0
        finally:
            if process.poll() is None:
                print("Test window still open", windows(process.pid), flush=True)
                process.kill()
                process.wait()
        print("PASS  Release EXE, Unicode filenames, single-instance handoff and close", flush=True)


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve())
