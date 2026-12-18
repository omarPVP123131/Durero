#!/usr/bin/env python3
"""HER-11 local integration smoke: HTTP, reload, errors and loopback-only guard."""
import json
import pathlib
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

binary = pathlib.Path(sys.argv[1]).resolve()

def write_document(path, body):
    path.write_text(f"title Preview HER-11\n\n{body}\n", encoding="utf-8")

def request(url, host=None):
    req = urllib.request.Request(url, headers={"Host": host} if host else {})
    try:
        with urllib.request.urlopen(req, timeout=1) as response:
            return response.status, response.read().decode("utf-8")
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf-8")

def wait_for(predicate, timeout=12):
    end = time.monotonic() + timeout
    last = None
    while time.monotonic() < end:
        try:
            last = predicate()
            if last:
                return last
        except (OSError, ValueError, json.JSONDecodeError):
            pass
        time.sleep(0.1)
    raise AssertionError(f"timeout esperando condición; último resultado: {last!r}")

with tempfile.TemporaryDirectory(prefix="durero-her11-") as temp:
    root = pathlib.Path(temp)
    source = root / "preview.dur"
    out = root / "out"
    write_document(source, "Texto inicial DELTA")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    process = subprocess.Popen(
        [str(binary), "serve", str(source), "--port", str(port), "--interval", "50", "--out", str(out)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    base = f"http://127.0.0.1:{port}"
    try:
        def initial_page():
            code, html = request(base + "/")
            return (code, html) if code == 200 and "Texto inicial DELTA" in html else None
        status, page = wait_for(initial_page)
        assert "Texto inicial DELTA" in page
        assert "__durero/status" in page and "location.reload()" in page
        code, _ = request(base + "/", host=f"127.0.0.1:{port}")
        assert code == 200
        code, _ = request(base + "/", host=f"localhost:{port}")
        assert code == 200
        code, status_body = request(base + "/__durero/status")
        assert code == 200 and json.loads(status_body)["ok"] is True
        revision = json.loads(status_body)["revision"]

        code, _ = request(base + "/secret", host=f"evil.example:{port}")
        assert code == 403, f"Host no local debería rechazarse, respondió {code}"
        code, _ = request(base + "/../../etc/passwd")
        assert code == 404, f"ruta arbitraria debería rechazarse, respondió {code}"

        write_document(source, "Texto editado SIGMA")
        def updated():
            code, payload = request(base + "/__durero/status")
            data = json.loads(payload)
            if code == 200 and data["revision"] > revision:
                return data
            return None
        new_status = wait_for(updated)
        assert new_status["ok"] is True
        _, page = request(base + "/")
        assert "Texto editado SIGMA" in page

        source.write_text("title Invalid\n\nend\n", encoding="utf-8")
        failed = wait_for(lambda: (lambda d: d if d["revision"] > new_status["revision"] and not d["ok"] else None)(json.loads(request(base + "/__durero/status")[1])))
        assert failed["ok"] is False
        _, page = request(base + "/")
        assert "No se pudo compilar el documento" in page

        write_document(source, "Recuperado OMEGA")
        recovered = wait_for(lambda: (lambda d: d if d["revision"] > failed["revision"] and d["ok"] else None)(json.loads(request(base + "/__durero/status")[1])))
        assert recovered["ok"] is True
        _, page = request(base + "/")
        assert "Recuperado OMEGA" in page
        print("HER-11 serve smoke: loopback HTTP, recarga, errores visibles, recuperación y rutas/Host restringidos OK")
    finally:
        process.terminate()
        try:
            process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=3)
