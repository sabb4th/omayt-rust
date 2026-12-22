#!/usr/bin/env python3
"""Mede comandos locais do omayt em processos novos, com dados isolados por versão."""
import argparse
import csv
import json
import math
import os
from pathlib import Path
import resource
import statistics
import subprocess
import sys
import tempfile
import time

VIDEO = "00000000005"
CASES = [
    ("version", ["--version"], 0),
    ("help", ["--help"], 0),
    ("history100", ["--internal-history"], 100),
    ("history2000", ["--internal-history"], 2000),
    ("list30", ["--internal-search"], 30),
    ("list300", ["--internal-search"], 300),
    ("list2000", ["--internal-search"], 2000),
    ("preview-new", ["--internal-preview", VIDEO], 0),
    ("preview-repeat", ["--internal-preview", VIDEO], 0),
    ("library300", ["-b"], 300),
]


def setup(home, image, audio):
    tools = home / "bin"
    thumbs = home / ".cache/omayt/thumbs_hd"
    lib = home / "Videos/omayt"
    for folder in (tools, thumbs, lib, home / ".config/omayt"):
        folder.mkdir(parents=True)
    for name, body in {"fzf": "cat >/dev/null\nexit 2", "curl": "exit 1",
                       "omarchy-theme-set-icons": "exit 0"}.items():
        path = tools / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)
    # O Python também usa urllib e inicia o prefetch se faltar algum JPEG.
    for i in range(2000):
        (thumbs / f"{i:011d}.jpg").hardlink_to(image)
        if i < 300:
            (lib / f"Faixa {i:011d} [{i:011d}].mp3").write_bytes(audio)
    return dict(HOME=str(home), LANG="C.UTF-8", OMAYT_LANG="pt",
                PATH=f"{tools}:/usr/local/bin:/usr/bin:/bin", OMAYT_NO_PREFETCH="1",
                FZF_PREVIEW_COLUMNS="60", FZF_PREVIEW_LINES="32")


def prepare(home, case, count):
    def videos(n):
        return json.dumps([dict(id=f"{i:011d}", title=f"Vídeo {i} é bom",
                                channel=f"Canal {i % 50}", duration="10:00") for i in range(n)])

    # A versão 1.7 substitui a lista ao abrir o histórico.
    (home / ".config/omayt/watch_history.json").write_text(
        videos(count if case.startswith("history") else 2000))
    (home / ".cache/omayt/last_list.json").write_text(
        videos(count if case.startswith("list") else 300))


def check_output(home, case, count, output):
    if case.startswith(("history", "list")):
        ids = [line.split(b"\t", 1)[0] for line in output.splitlines() if not line.startswith(b"__")]
        ok = ids == [f"{i:011d}".encode() for i in range(count)]
    elif case.startswith("preview"):
        ok = b"\x1bP" in output and "Vídeo 5 é bom".encode() in output
    elif case == "library300":
        ok = len(json.loads((home / ".cache/omayt/library_index.json").read_text())) == count
    else:
        ok = b"omayt" in output
    if not ok:
        raise ValueError(f"Saída inesperada em {home.name}/{case}")


def measure(cmd, env, validate):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.perf_counter_ns()
    result = subprocess.run(cmd, env=env, check=True, stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE if validate else subprocess.DEVNULL)
    elapsed = time.perf_counter_ns() - start
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return result.stdout, (elapsed, round((after.ru_utime - before.ru_utime) * 1e6),
                           round((after.ru_stime - before.ru_stime) * 1e6))


def benchmark(folder, commands, runs):
    image = folder / "frame.jpg"
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i",
                    "testsrc2=size=640x360", "-frames:v", "1", str(image)], check=True)
    if image.stat().st_size <= 1000:
        raise ValueError("JPEG pequeno demais para o cache")
    audio = subprocess.check_output(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi",
                                     "-i", "sine=duration=0.1", "-f", "mp3", "-"])
    envs = {name: setup(folder / name, image, audio) for name in commands}
    samples = []
    names = list(commands)
    print("| Caso | " + " | ".join(f"{n} p50 / p95 (ms)" for n in names) + " | Python / Rust |")
    print("|---|" + "---:|" * (len(names) + 1))
    for case, args, count in CASES:
        times = {name: [] for name in names}
        for name in names:
            prepare(folder / name, case, count)
        for i in range(-2, runs):
            # Alterna a ordem para distribuir variações de carga entre as versões.
            first = i % len(names)
            for name in names[first:] + names[:first]:
                home = folder / name
                if case == "preview-new":
                    for cached in (home / ".cache/omayt/thumbs_hd").glob("*.sixel"):
                        cached.unlink()
                output, metrics = measure(commands[name] + args, envs[name], i == -2)
                if i == -2:
                    check_output(home, case, count, output)
                if i >= 0:
                    samples.append((case, name, i + 1, *metrics))
                    times[name].append(metrics[0] / 1e6)
        medians = {n: statistics.median(times[n]) for n in names}
        p95 = math.ceil(runs * 0.95) - 1
        cells = [f"{medians[n]:.3f} / {sorted(times[n])[p95]:.3f}" for n in names]
        ratio = medians["python"] / medians["rust"]
        print(f"| {case} | " + " | ".join(cells) + f" | {ratio:.2f}× |", flush=True)
    return samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rust")
    parser.add_argument("python")
    parser.add_argument("runs", type=int, nargs="?", default=30)
    parser.add_argument("--previous", help="Binário Rust anterior para comparação")
    parser.add_argument("--csv", type=Path, help="Grava cada amostra, sem os aquecimentos")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("Informe pelo menos uma repetição")
    commands = {"python": [sys.executable, args.python]}
    if args.previous:
        commands["previous"] = [args.previous]
    commands["rust"] = [args.rust]
    with tempfile.TemporaryDirectory(prefix="omayt-bench-") as tmp:
        samples = benchmark(Path(tmp), commands, args.runs)
    if args.csv:
        with args.csv.open("w", newline="") as file:
            writer = csv.writer(file, lineterminator="\n")
            writer.writerow(["case", "version", "run", "wall_ns", "user_us", "system_us"])
            writer.writerows(samples)


if __name__ == "__main__":
    main()
