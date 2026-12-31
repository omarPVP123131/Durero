#!/usr/bin/env python3
"""Fetch the pinned official Ábada executable and verify its archive SHA-256."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import stat
import tarfile
import tempfile
from typing import BinaryIO
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
LOCK = ROOT / "tools" / "abada-assets.lock.json"
MAX_ARCHIVE_BYTES = 32 * 1024 * 1024
MAX_EXECUTABLE_BYTES = 64 * 1024 * 1024


def read_bounded(handle: BinaryIO) -> bytes:
    payload = handle.read(MAX_EXECUTABLE_BYTES + 1)
    if len(payload) > MAX_EXECUTABLE_BYTES:
        raise SystemExit("el ejecutable extraído excede 64 MiB")
    return payload


def native_target() -> str:
    system = platform.system().lower()
    machine = platform.machine().lower()
    if system == "linux" and machine in {"x86_64", "amd64"}:
        return "x86_64-unknown-linux-gnu"
    if system == "windows" and machine in {"x86_64", "amd64"}:
        return "x86_64-pc-windows-msvc"
    if system == "darwin" and machine in {"arm64", "aarch64"}:
        return "aarch64-apple-darwin"
    raise SystemExit(f"no hay asset upstream fijado para {system}/{machine}")


def download(url: str, destination: Path) -> str:
    request = urllib.request.Request(url, headers={"User-Agent": "Durero-Abada-Asset-Installer/1", "Accept": "application/octet-stream"})
    digest = hashlib.sha256()
    total = 0
    with urllib.request.urlopen(request, timeout=60) as response, destination.open("wb") as output:
        if not response.geturl().startswith("https://"):
            raise SystemExit("la descarga de Ábada no terminó en HTTPS")
        while chunk := response.read(1024 * 1024):
            total += len(chunk)
            if total > MAX_ARCHIVE_BYTES:
                raise SystemExit(f"el asset de Ábada excede {MAX_ARCHIVE_BYTES} bytes")
            digest.update(chunk)
            output.write(chunk)
    return digest.hexdigest()


def extract_checked(archive: Path, asset: dict, destination: Path) -> None:
    member_name = asset["member"]
    payload: bytes | None = None
    if asset["name"].endswith(".tar.gz"):
        with tarfile.open(archive, "r:gz") as bundle:
            for member in bundle.getmembers():
                # Solo extraemos el ejecutable con el nombre esperado; no se
                # materializan rutas, enlaces ni otros miembros del tarball.
                if member.name == member_name:
                    if not member.isfile():
                        raise SystemExit("el miembro de Ábada no es un archivo regular")
                    if member.size > MAX_EXECUTABLE_BYTES:
                        raise SystemExit("el ejecutable extraído excede 64 MiB")
                    handle = bundle.extractfile(member)
                    if handle is None:
                        raise SystemExit("no se pudo leer el ejecutable del tarball de Ábada")
                    payload = read_bounded(handle)
                    break
    elif asset["name"].endswith(".zip") and zipfile.is_zipfile(archive):
        with zipfile.ZipFile(archive) as bundle:
            for member in bundle.infolist():
                if member.filename == member_name:
                    mode = member.external_attr >> 16
                    if stat.S_ISLNK(mode) or member.is_dir():
                        raise SystemExit("el miembro de Ábada no es un archivo regular")
                    if member.file_size > MAX_EXECUTABLE_BYTES:
                        raise SystemExit("el ejecutable extraído excede 64 MiB")
                    with bundle.open(member) as handle:
                        payload = read_bounded(handle)
                    break
    elif asset["name"].endswith(".zip"):
        # El asset oficial Windows de rc.1 tiene extensión .zip pero está
        # serializado como tar sin compresión; el SHA pinned evita ambigüedad.
        with tarfile.open(archive, "r:*") as bundle:
            for member in bundle.getmembers():
                if member.name == member_name:
                    if not member.isfile():
                        raise SystemExit("el miembro de Ábada no es un archivo regular")
                    if member.size > MAX_EXECUTABLE_BYTES:
                        raise SystemExit("el ejecutable extraído excede 64 MiB")
                    handle = bundle.extractfile(member)
                    if handle is None:
                        raise SystemExit("no se pudo leer el ejecutable del tar de Ábada")
                    payload = read_bounded(handle)
                    break
    else:
        raise SystemExit(f"formato de asset no reconocido: {asset['name']}")

    if not payload:
        raise SystemExit(f"el asset no contiene {member_name}")
    if len(payload) > 64 * 1024 * 1024:
        raise SystemExit("el ejecutable extraído excede 64 MiB")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(payload)
    if os.name != "nt":
        destination.chmod(0o755)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", default="auto", help="Rust target triple, o auto para la máquina actual")
    parser.add_argument("--dest", type=Path, default=Path.home() / ".cache" / "durero" / "abada")
    args = parser.parse_args()

    lock = json.loads(LOCK.read_text(encoding="utf-8"))
    target = native_target() if args.target == "auto" else args.target
    asset = lock["assets"].get(target)
    if asset is None:
        raise SystemExit(f"sin asset Ábada fijado para {target}; targets disponibles: {', '.join(lock['assets'])}")

    filename = asset["name"]
    url = f"https://github.com/{lock['repository']}/releases/download/{lock['tag']}/{filename}"
    dest_dir = args.dest.expanduser().resolve()
    executable = dest_dir / asset["member"]

    with tempfile.TemporaryDirectory(prefix="durero-abada-") as tmp:
        archive = Path(tmp) / filename
        digest = download(url, archive)
        if digest.lower() != asset["sha256"].lower():
            raise SystemExit(f"SHA-256 incorrecto para {filename}: {digest} (esperado {asset['sha256']})")
        archive_format = "zip" if filename.endswith(".zip") and zipfile.is_zipfile(archive) else ("tar" if filename.endswith(".zip") else "tar.gz")
        extract_checked(archive, asset, executable)

    provenance = {
        "repository": lock["repository"],
        "tag": lock["tag"],
        "asset": filename,
        "archive_format": archive_format,
        "target": target,
        "sha256": digest,
    }
    (dest_dir / "abada-release.json").write_text(json.dumps(provenance, indent=2) + "\n", encoding="utf-8")
    print(executable)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
