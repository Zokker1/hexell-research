"""Build an unsigned local Windows x64 release package for Hexell Research (T24)."""
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "dist-release"
STAGE = OUT / "Hexell-Research-0.1.0-windows-x64"
ZIP_PATH = OUT / "Hexell-Research-0.1.0-windows-x64.zip"
SHA_PATH = OUT / "Hexell-Research-0.1.0-windows-x64.zip.sha256"

INSTALL_PS1 = r'''param(
    [Parameter(Mandatory=$true)][string]$InstallDir,
    [Parameter(Mandatory=$true)][string]$DataDir
)
$ErrorActionPreference = 'Stop'
$src = Split-Path -Parent $MyInvocation.MyCommand.Path
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
foreach ($f in @('hexel-research.exe', 'USER_GUIDE.md', 'RELEASE_NOTES.md', 'LICENSES.md', 'manifest.json', 'uninstall.ps1')) {
    Copy-Item -Force -Path (Join-Path $src $f) -Destination (Join-Path $InstallDir $f)
}
Write-Host "Installed Hexell Research 0.1.0 (unsigned) to $InstallDir (data dir preserved: $DataDir)"
'''

UNINSTALL_PS1 = r'''param(
    [Parameter(Mandatory=$true)][string]$InstallDir,
    [Parameter(Mandatory=$true)][string]$DataDir,
    [switch]$PurgeData,
    [string]$ConfirmPurge = ''
)
$ErrorActionPreference = 'Stop'
foreach ($f in @('hexel-research.exe', 'USER_GUIDE.md', 'RELEASE_NOTES.md', 'LICENSES.md', 'manifest.json', 'uninstall.ps1')) {
    $target = Join-Path $InstallDir $f
    if (Test-Path -LiteralPath $target) {
        Remove-Item -Force -LiteralPath $target
    }
}
if ($PurgeData) {
    $leaf = Split-Path -Leaf $DataDir
    if ([string]::IsNullOrWhiteSpace($ConfirmPurge) -or $ConfirmPurge -ne $leaf) {
        Write-Error "Purge refused: ConfirmPurge must exactly match '$leaf'"
        exit 2
    }
    if (Test-Path -LiteralPath $DataDir) {
        Remove-Item -Recurse -Force -LiteralPath $DataDir
    }
    Write-Host "Purged data directory: $DataDir"
} else {
    Write-Host "Uninstalled program files from $InstallDir (user data preserved at $DataDir)"
}
'''


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    print("Building frontend...")
    subprocess.run(["npm.cmd", "--prefix", "apps/desktop", "run", "build"], cwd=ROOT, check=True)

    print("Building release binary (offline, locked, no fixture feature, remapped paths)...")
    env = dict(os.environ)
    env.pop("RUSTFLAGS", None)
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join([
        f"--remap-path-prefix={ROOT}=/src",
        f"--remap-path-prefix={Path.home()}=/home",
    ])
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--offline", "-p", "hexel-research", "--features", "custom-protocol",
         "--target-dir", str(ROOT / "target" / "package")],
        cwd=ROOT,
        env=env,
        check=True,
    )

    # A folder of its own: the user's open application (target/release) does not lock the file.
    exe = ROOT / "target" / "package" / "release" / "hexel-research.exe"
    if not exe.is_file():
        raise FileNotFoundError(exe)

    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)

    shutil.copy2(exe, STAGE / "hexel-research.exe")
    shutil.copy2(ROOT / "docs" / "user" / "USER_GUIDE.md", STAGE / "USER_GUIDE.md")
    shutil.copy2(ROOT / "docs" / "user" / "RELEASE_NOTES.md", STAGE / "RELEASE_NOTES.md")
    shutil.copy2(ROOT / "docs" / "user" / "LICENSES.md", STAGE / "LICENSES.md")
    (STAGE / "install.ps1").write_text(INSTALL_PS1, encoding="utf-8")
    (STAGE / "uninstall.ps1").write_text(UNINSTALL_PS1, encoding="utf-8")

    files_meta = {}
    for p in sorted(STAGE.iterdir()):
        if p.is_file():
            files_meta[p.name] = {
                "size": p.stat().st_size,
                "sha256": sha256_file(p),
            }

    manifest = {
        "name": "Hexell Research",
        "version": "0.1.0",
        "target": "x86_64-pc-windows-msvc",
        "signed": False,
        "packaging": "portable_zip_with_powershell_scripts",
        "nsis_available": False,
        "built_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "files": files_meta,
    }
    (STAGE / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    OUT.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(ZIP_PATH, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for p in sorted(STAGE.iterdir()):
            if p.is_file():
                z.write(p, arcname=p.name)

    zip_sha = sha256_file(ZIP_PATH)
    SHA_PATH.write_text(f"{zip_sha}  {ZIP_PATH.name}\n", encoding="utf-8")
    print(f"PACKAGED {ZIP_PATH} ({ZIP_PATH.stat().st_size} bytes) sha256={zip_sha}")


if __name__ == "__main__":
    main()
