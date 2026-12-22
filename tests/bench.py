#!/usr/bin/env python3
"""Compara o tempo das versões Rust e Python do omayt com os mesmos dados locais.

Uso: python3 tests/bench.py ./target/release/omayt ../omayt/omayt [repetições]
"""
import json, os, statistics, subprocess, sys, tempfile, time
from pathlib import Path

rust, py = sys.argv[1], sys.argv[2]
runs = int(sys.argv[3]) if len(sys.argv) > 3 else 30
home = Path(tempfile.mkdtemp(prefix="omayt-bench-"))
(home / "bin").mkdir()
for name, body in {"fzf": "cat >/dev/null\nexit 2", "curl": "exit 1", "omarchy-theme-set-icons": "exit 0"}.items():
    p = home / "bin" / name
    p.write_text(f"#!/bin/sh\n{body}\n")
    p.chmod(0o755)

ids = [f"{i:011d}" for i in range(2000)]
cfg = home / ".config/omayt"; cfg.mkdir(parents=True)
(cfg / "watch_history.json").write_text(json.dumps(
    [{"id": v, "title": f"Vídeo {i} \u00e9 bom", "channel": f"Canal {i % 50}", "duration": "10:00"} for i, v in enumerate(ids)]))
cache = home / ".cache/omayt"; cache.mkdir(parents=True)
results = json.dumps(
    [{"id": v, "title": f"Resultado {i}", "channel": "Canal", "duration": "03:32", "views": "1 mi"} for i, v in enumerate(ids[:300])])
lib = home / "Videos/omayt"; lib.mkdir(parents=True)
for v in ids[:300]:
    (lib / f"Faixa {v} [{v}].mp3").write_bytes(b"\0" * 64)

env = {"HOME": str(home), "LANG": "C.UTF-8", "XDG_CONFIG_HOME": str(home / ".config"),
       "XDG_CACHE_HOME": str(home / ".cache"), "XDG_DATA_HOME": str(home / "data"),
       "OMAYT_NO_PREFETCH": "1", "PATH": f"{home}/bin:/usr/local/bin:/usr/bin:/bin"}

cases = [
    ("--version", ["--version"]),
    ("--help", ["--help"]),
    ("histórico (2000 itens)", ["--internal-history"]),
    ("lista de busca (300 itens)", ["--internal-search"]),
    ("prévia de vídeo", ["--internal-preview", ids[5]]),
    ("biblioteca (300 arquivos)", ["-b"]),
]

def measure(cmd):
    # Older versions replace the saved search when reading history.
    (cache / "last_list.json").write_text(results)
    out = []
    for _ in range(runs + 2):
        t = time.perf_counter()
        subprocess.run(cmd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        out.append((time.perf_counter() - t) * 1000)
    return statistics.median(out[2:])

print("| Operação | Python (ms) | Rust (ms) | Ganho |")
print("|---|---:|---:|---:|")
for label, args in cases:
    p = measure(["python3", py, *args])
    r = measure([rust, *args])
    print(f"| {label} | {p:.1f} | {r:.1f} | {p / r:.1f}× |")
subprocess.run(["rm", "-rf", str(home)])
