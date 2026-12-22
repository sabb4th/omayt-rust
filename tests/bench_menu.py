#!/usr/bin/env python3
"""Mede a abertura do menu via PTY no Linux. Uso e dados de entrada no README."""
import argparse
import csv
import json
import os
from pathlib import Path
import pty
import select
import signal
import sys
import tempfile
import termios
import time

from bench import prepare

END = b"\x1b[?2026l"


def read_until(fd, deadline, first_frame=False):
    data = bytearray()
    while (left := deadline - time.monotonic()) > 0:
        if not select.select([fd], [], [], left)[0]:
            break
        chunk = os.read(fd, 65536)
        if not chunk:
            raise EOFError("PTY fechado antes da leitura")
        data.extend(chunk)
        if first_frame and END in data:
            break
    return data


def measure(cmd, home, size, idle):
    env = dict(HOME=str(home), LANG="C.UTF-8", TERM="xterm-256color", OMAYT_LANG="pt",
               PATH="/usr/bin:/bin", OMAYT_NO_PREFETCH="1")
    start = time.perf_counter_ns()
    pid, fd = pty.fork()
    if pid == 0:
        termios.tcsetwinsize(0, size)
        os.execve(cmd[0], cmd, env)
    try:
        frame = read_until(fd, time.monotonic() + 5, first_frame=True)
        elapsed = time.perf_counter_ns() - start
        if END not in frame or b"Menu principal" not in frame:
            raise ValueError(f"Menu incompleto em {cmd}")
        expected = {"baseline": "", "nerd": "", "emoji": "🔍"}.get(home.name)
        if expected and expected.encode() not in frame:
            raise ValueError(f"Ícone ausente em {home.name}")
        status = Path(f"/proc/{pid}/smaps_rollup").read_text()
        rss = next(int(s.split()[1]) for s in status.splitlines() if s.startswith("Rss:"))
        output = read_until(fd, time.monotonic() + 1) if idle else None
        os.write(fd, b"q")
        for _ in range(200):
            child, status = os.waitpid(pid, os.WNOHANG)
            if child:
                if os.waitstatus_to_exitcode(status):
                    raise RuntimeError(f"Falha ao sair de {cmd}")
                return elapsed, rss, len(frame), len(output) if idle else ""
            time.sleep(0.005)
        raise TimeoutError("Menu não encerrou")
    finally:
        os.close(fd)
        try:
            child, _ = os.waitpid(pid, os.WNOHANG)
            if not child:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)
        except ChildProcessError:
            pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rust")
    parser.add_argument("python", nargs="?")
    parser.add_argument("previous", nargs="?")
    parser.add_argument("--icons", action="store_true", help="Compara Nerd Fonts e Emoji")
    parser.add_argument("--baseline", help="Binário anterior ao seletor para a série de ícones")
    args = parser.parse_args()
    if args.icons:
        commands = [("nerd", [args.rust]), ("emoji", [args.rust])]
        if args.baseline:
            commands.insert(0, ("baseline", [args.baseline]))
    elif args.baseline:
        parser.error("--baseline requer --icons")
    elif args.python and args.previous:
        commands = [("python", [sys.executable, args.python]),
                    ("previous", [args.previous]), ("rust", [args.rust])]
    else:
        parser.error("Informe a versão Python e o binário anterior ou use --icons")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["cols", "rows", "version", "run", "wall_ns", "rss_kib",
                     "first_bytes", "idle_bytes_1s"])
    with tempfile.TemporaryDirectory(prefix="omayt-menu-") as tmp:
        for name, _ in commands:
            home = Path(tmp) / name
            (home / ".cache/omayt").mkdir(parents=True)
            (home / ".config/omayt").mkdir(parents=True)
            prepare(home, "history100", 100)
            if name in ("nerd", "emoji"):
                (home / ".config/omayt/settings.json").write_text(json.dumps({"icons": name}))
        for rows, cols in [(24, 80), (32, 160)]:
            for i in range(-2, 30):
                first = i % len(commands)
                for name, cmd in commands[first:] + commands[:first]:
                    sample = measure(cmd, Path(tmp) / name, (rows, cols), 0 <= i < 3)
                    if i >= 0:
                        writer.writerow([cols, rows, name, i + 1, *sample])


if __name__ == "__main__":
    main()
