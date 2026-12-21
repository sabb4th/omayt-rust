"""Offline reference for cargo test oracle -- --ignored. Never run the user's player."""
import contextlib
import io
import math
import os
import runpy
import sys
from unittest.mock import Mock, patch

# The caller provides an isolated HOME and a path to the unmodified Python program.
omayt = runpy.run_path(sys.argv[1])


def frame(render, *args):
    with contextlib.redirect_stdout(io.StringIO()) as out:
        render(*args)
    print(out.getvalue(), end="\0")


def menu():
    ui = omayt["OmarchyMainMenu"]()
    ui.start_time = 0.0
    items = ui._build_menu_items()
    layouts = [((100, 32), 0.0), ((120, 36), 1.625), ((80, 24), 3.25)]
    layouts.extend(((100, 28), i * 0.065) for i in range(16))
    for size, phase in layouts:
        with patch("shutil.get_terminal_size", return_value=os.terminal_size(size)), \
             patch("time.time", return_value=phase):
            for ui.selected in ui._selectable_indices(items):
                frame(ui._render_main_frame, items)


def music():
    video = dict(title="Teste", channel="Canal", duration="02:45")
    player = omayt["CavaVisualizerPlayer"](video, [], "[2/3]")
    player.ipc_path = os.path.join(os.environ["HOME"], "unused")
    player._start_audio_capture = player._start_mpv_ipc_poller = lambda: None
    player.time_pos, player.duration = 57.25, 165.0
    player.ring_l = [math.sin(math.tau * 12 * i / 512) * 0.95 for i in range(512)]
    player.ring_r = [math.sin(math.tau * 102 * i / 512) * 0.5 for i in range(512)]
    # Exercise the original FFT, gravity, peak caps and renderer in the actual
    # animation loop. Only replace the clock, terminal and external processes.
    output = sys.stdout
    render = player._render_frame
    steps = iter(range(12))

    def tick(_):
        n = next(steps)
        clock.return_value = 42.125 + n * 0.025
        player.last_real_audio_ts = clock.return_value if n < 6 else 0.0
        player.style_idx = n % 3
        player.paused = n >= 9
        player.running = n < 11

    def capture(*args):
        with contextlib.redirect_stdout(output):
            frame(render, *args)

    player._render_frame = capture
    process = Mock(returncode=0)
    process.poll.return_value = None
    with patch("builtins.open", side_effect=OSError), \
         patch("subprocess.Popen", return_value=process), \
         patch("shutil.get_terminal_size", return_value=os.terminal_size((180, 32))), \
         patch("time.time") as clock, patch("time.sleep", side_effect=tick), \
         contextlib.redirect_stdout(io.StringIO()):
        player.run()


{"menu": menu, "music": music}[sys.argv[2]]()
