#!/usr/bin/env python3
"""Smoke-test and package a native Durero release executable."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile


def run(command: list[str], *, cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(command, cwd=cwd, text=True, capture_output=True)
    if result.returncode:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        raise SystemExit(f"falló ({result.returncode}): {' '.join(command)}")
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()

    root = Path(__file__).resolve().parents[1]
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
    if not target_dir.is_absolute():
        target_dir = root / target_dir
    binary_name = "durero.exe" if "windows" in args.target else "durero"
    binary = target_dir / args.target / "release" / binary_name
    if not binary.is_file():
        raise SystemExit(f"no existe el ejecutable esperado: {binary}")

    abada_env = os.environ.get("DURERO_ABADA_BIN")
    if not abada_env:
        raise SystemExit("DURERO_ABADA_BIN debe apuntar al ejecutable Ábada descargado y verificado")
    abada_binary = Path(abada_env).resolve()
    if not abada_binary.is_file():
        raise SystemExit(f"no existe el ejecutable Ábada esperado: {abada_binary}")
    abada_provenance = abada_binary.parent / "abada-release.json"
    if not abada_provenance.is_file():
        raise SystemExit(f"falta procedencia SHA-256 de Ábada: {abada_provenance}")
    provenance = json.loads(abada_provenance.read_text(encoding="utf-8"))
    if provenance.get("target") != args.target:
        raise SystemExit(f"target del checker {provenance.get('target')} no coincide con Durero {args.target}")

    version_output = run([str(binary), "--version"])
    if args.version not in version_output.stdout + version_output.stderr:
        raise SystemExit(f"--version no anuncia {args.version}: {version_output.stdout}{version_output.stderr}")

    # Ejercita el binario como lo usaría una persona: init, check y emisión real.
    with tempfile.TemporaryDirectory(prefix="durero-release-smoke-") as tmp:
        work = Path(tmp)
        project = work / "mi-documento"
        output = work / "salida"
        run([str(binary), "init", str(project)])
        run([str(binary), "check", str(project / "main.dur")])
        run([str(binary), str(project / "main.dur"), "--out", str(output)])
        for name in ("main.pdf", "main.html"):
            artifact = output / name
            if not artifact.is_file() or artifact.stat().st_size == 0:
                raise SystemExit(f"smoke test: no se generó {name}")
    print("Smoke test OK: --version, init, check, PDF y HTML")

    archive_root = root / "dist"
    archive_root.mkdir(exist_ok=True)
    stem = f"durero-v{args.version}-{args.target}"
    stage = Path(tempfile.mkdtemp(prefix="durero-package-"))
    try:
        payload = stage / f"durero-v{args.version}-{args.target}"
        payload.mkdir()
        shutil.copy2(binary, payload / binary_name)
        abada_name = "abada_checker.exe" if "windows" in args.target else "abada_checker"
        shutil.copy2(abada_binary, payload / abada_name)
        shutil.copy2(abada_provenance, payload / "abada-release.json")
        for license_name in ("LICENSE-APACHE", "LICENSE-MIT"):
            shutil.copy2(root / license_name, payload / license_name)
        (payload / "LEEME.txt").write_text(
            "Durero v" + args.version + " — binario nativo\n"
            "Target: " + args.target + "\n\n"
            "Este paquete incluye Durero, abada_checker y las licencias.\n"
            "Mantenga ambos ejecutables juntos; puede definir DURERO_ABADA_BIN\n"
            "para seleccionar otro checker. abada-release.json registra tag y SHA-256.\n"
            "Ejecute durero --help para ver las opciones.\n"
            "El smoke test verificó --version, init, check y la generación de PDF/HTML.\n",
            encoding="utf-8",
        )

        suffix = ".zip" if "windows" in args.target else ".tar.gz"
        archive = archive_root / (stem + suffix)
        if suffix == ".zip":
            with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                for file in sorted(payload.iterdir()):
                    zf.write(file, arcname=f"{payload.name}/{file.name}")
        else:
            with tarfile.open(archive, "w:gz") as tf:
                for file in sorted(payload.iterdir()):
                    tf.add(file, arcname=f"{payload.name}/{file.name}")

        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum = archive.with_name(archive.name + ".sha256")
        checksum.write_text(f"{digest}  {archive.name}\n", encoding="ascii")
        print(f"Empaquetado y probado: {archive} ({archive.stat().st_size} bytes)")
        print(f"SHA-256: {digest}")
    finally:
        shutil.rmtree(stage, ignore_errors=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
