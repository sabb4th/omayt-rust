"""Exercise the built binary in a PTY, without YouTube, speakers or a real microphone."""
import json
import os
from pathlib import Path
import pty
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import termios
import time

BIN = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/omayt").resolve()
ANSI = re.compile(rb"\x1b\[[0-9;:?]*[ -/]*[@-~]")


def prepare(home):
    settings = home / ".config/omayt/settings.json"
    settings.parent.mkdir(parents=True)
    settings.write_text(json.dumps({"lang": "fr", "custom": True}))
    music = home / "Videos/omayt"
    music.mkdir(parents=True)
    tone = music / "Estéreo.wav"
    subprocess.run([
        "ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i",
        "aevalsrc=0.85*sin(2*PI*375*t)|0.64*sin(2*PI*3200*t):s=16000:d=12",
        "-metadata", "artist=Artista", tone,
    ], check=True)
    shutil.copy(tone, music / "Segundo.wav")
    tools = home / "bin"
    tools.mkdir()

    def stub(name, script):
        path = tools / name
        path.write_text("#!/bin/sh\nset -eu\n" + script + "\n")
        path.chmod(0o700)

    stub("curl", "exit 1")
    stub("stty", """
        printf '%s\\n' "$*" >> "$HOME/stty.log"
        exec /usr/bin/stty "$@"
    """)
    stub("parec", "exit 1")
    stub("pw-record", """
        printf '%s\\n' "$@" > "$HOME/capture"
        exec ffmpeg -nostdin -v error -re -i "$HOME/Videos/omayt/Estéreo.wav" -f s16le -
    """)
    stub("yt-dlp", """
        case "$*" in
           *--flat-playlist*) echo '{"entries":[{"id":"01234567890","title":"Sinal stereo","channel":"Canal","duration":12}]}' ;;
           *) echo '{"url":"https://example.invalid/tone"}' ;;
        esac
    """)
    # Play the fixture through real mpv, replacing only the remote media URL.
    stub("mpv", """
        for arg do
            shift
            if [ "$arg" = https://example.invalid/tone ]; then arg="$HOME/Videos/omayt/Estéreo.wav"; fi
            set -- "$@" "$arg"
        done
        exec /usr/bin/mpv --no-config --ao=null "$@"
    """)


def exercise(home, tty):
    def send(keys):
        os.write(tty, keys.encode())

    def expect(text, timeout=5):
        pending = bytearray()
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if not select.select([tty], [], [], 0.1)[0]:
                continue
            data = os.read(tty, 65536)
            if not data:
                break
            pending.extend(data)
            if text.encode() in ANSI.sub(b"", pending):
                return
        raise AssertionError(f"Expected {text!r}, got {ANSI.sub(b'', pending)[-600:].decode(errors='replace')!r}")

    expect("██████╗")
    expect("Sair do omayt")
    stty = home / "stty.log"
    initial_calls = len(stty.read_text().splitlines())
    for _ in range(10):
        expect("██████╗")
    calls = stty.read_text().splitlines()
    assert len(calls) == initial_calls, f"stty during menu animation: {calls[initial_calls:]}"
    termios.tcsetwinsize(tty, (24, 80))
    expect("omayt v")
    termios.tcsetwinsize(tty, (12, 32))
    expect("[3] 󰋚  Histórico")
    send("G")
    expect("┃ ❯ [0] 󰗼  Sair")
    send("7")
    expect("[i] Ícones  Nerd Fonts")
    send("i")
    expect("[i] Ícones  Emoji")
    send("q")
    expect("[7] 🔧 Ajustes")
    settings = home / ".config/omayt/settings.json"
    assert json.loads(settings.read_text())["icons"] == "emoji"
    # A separate process must load the same style, even with OMAYT_LANG set.
    env = dict(HOME=str(home), PATH=f"{home}/bin:/usr/bin:/bin", OMAYT_LANG="pt")
    assert subprocess.check_output([BIN, "--help"], env=env, text=True).startswith("📺 omayt")
    assert "🔍" in subprocess.check_output([BIN, "--internal-search"], env=env, text=True)
    termios.tcsetwinsize(tty, (32, 160))
    expect("██████╗")
    send("4")
    expect("🎵 Buscar música (modo Cava)")
    send("café\x1bf")
    expect("🔎 Filtro de pesquisa")
    send("5")
    expect("Mais vistos")
    send("\r")
    expect("Sinal stereo")
    state = json.loads((home / ".cache/omayt/state.json").read_text())
    assert (state["query"], state["filter"]) == ("café", "views")
    send("\r")
    expect("Barras clássicas Cava")
    expect("██")
    # Measure complete frames emitted to the PTY, including the rendering cost.
    for i in range(61):
        expect_frame = b"\x1b[?2026l"
        data = bytearray()
        while expect_frame not in data:
            if not select.select([tty], [], [], 3)[0]:
                raise AssertionError("Cava stopped rendering")
            data.extend(os.read(tty, 65536))
        if i == 0:
            started = time.monotonic()
    print(f"Cava PTY: {60 / (time.monotonic() - started):.1f} FPS")
    args = (home / "capture").read_text()
    assert "--rate=16000" in args and "--channels=2" in args
    send("v")
    expect("Espelho estéreo (Monstercat)")
    send("\t")
    expect("Centralizado simétrico")
    termios.tcsetwinsize(tty, (24, 80))
    expect("╰" + "─" * 74 + "╯")
    expect("▔")
    termios.tcsetwinsize(tty, (8, 30))
    expect("[Espaço] [←/→]")
    termios.tcsetwinsize(tty, (27, 98))
    expect("╰" + "─" * 92 + "╯")
    expect("[v] Estilo")
    send(" ")
    expect("Em pausa")
    send("m")
    expect("Em pausa • Mudo")
    send("q")
    expect("Sinal stereo")
    send("\x1b")
    expect("Menu principal")
    termios.tcsetwinsize(tty, (32, 160))
    expect("██████╗")
    send("3")
    expect("Histórico de vídeos assistidos")
    send("\x1b")
    expect("Retomar última busca")
    send("2")
    expect("Última busca: café")
    send("\x1b")
    expect("Menu principal")
    send("6")
    expect("Estéreo")
    send("\x1bp")
    expect("[1/2]")
    send("b")
    expect("[2/2]")
    send("q")
    expect("Estéreo")
    send("\x1b")
    expect("Menu principal")
    send("7")
    expect("Armazenamento local")
    send("i")
    expect("[i] Ícones  Nerd Fonts")
    send("q")
    expect("󰕧 Menu principal")
    assert json.loads(settings.read_text()) == {"lang": "fr", "custom": True, "icons": "nerd"}
    assert json.loads((home / ".cache/omayt/state.json").read_text()) == state
    send("q")
    assert json.loads((home / ".config/omayt/watch_history.json").read_text())[0]["id"] == "01234567890"


def run(home):
    prepare(home)
    env = dict(
        HOME=str(home), PATH=f"{home}/bin:/usr/bin:/bin", TMPDIR=str(home),
        LANG="C.UTF-8", TERM="xterm-256color", OMAYT_LANG="pt", OMAYT_NO_PREFETCH="1",
    )
    pid, tty = pty.fork()
    if pid == 0:
        termios.tcsetwinsize(0, (32, 160))
        os.execve(BIN, [str(BIN)], env)
    try:
        exercise(home, tty)
        for _ in range(100):
            child, status = os.waitpid(pid, os.WNOHANG)
            if child:
                assert os.waitstatus_to_exitcode(status) == 0
                assert termios.tcgetattr(tty)[3] & termios.ECHO
                return
            time.sleep(0.02)
        raise TimeoutError("omayt did not exit")
    except BaseException:
        try:
            os.killpg(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        raise
    finally:
        os.close(tty)


with tempfile.TemporaryDirectory(prefix="omayt-pty-") as tmp:
    run(Path(tmp))
print("OK: menu, UTF-8, filter, fzf, mpv, PCM, styles, resize, playlist and terminal restoration")
