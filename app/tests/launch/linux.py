"""Drives an installed app on Linux the way a person does, and checks that its window survives.

Usage: linux.py <app command> <folder for screenshots>
Needs a display with a window manager, plus xdotool, wmctrl and ImageMagick.
"""

import http.server
import math
import os
import signal
import struct
import subprocess
import sys
import threading
import time

app, shots = sys.argv[1], sys.argv[2]
problems = []


def tone():
    """One second of a quiet tone, as a WAV file."""
    rate = 8000
    samples = b"".join(
        struct.pack("<h", int(2000 * math.sin(2 * math.pi * 440 * n / rate))) for n in range(rate)
    )
    head = struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", 36 + len(samples), b"WAVE", b"fmt ", 16, 1, 1,
                       rate, rate * 2, 2, 16, b"data", len(samples))
    return head + samples


def clip():
    """One second of picture and sound, as an MP4 file."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "clip.mp4"), "rb") as file:
        return file.read()


def opening():
    """What a range request for the start of a video returns: a description without any picture."""
    whole = clip()
    return whole[:whole.index(b"mdat") - 4]


MEDIA = {
    "/tone.wav": ("audio/wav", tone()),
    "/opening.mp4": ("video/mp4", opening()),
    "/clip.mp4": ("video/mp4", clip()),
}


class Media(http.server.BaseHTTPRequestHandler):
    asked = []

    def do_GET(self):
        Media.asked.append(self.path)
        kind, body = MEDIA[self.path]
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def run(*command):
    return subprocess.run(command, capture_output=True, text=True)


def page():
    """The process that draws the window, or None. A dead one waiting for its parent does not count."""
    for entry in os.listdir("/proc"):
        try:
            with open(f"/proc/{entry}/stat") as file:
                name, state = file.read().split("(", 1)[1].rsplit(")", 1)
        except (OSError, IndexError):
            continue
        if name.startswith("WebKitWebProces") and state.split()[0] != "Z":
            return int(entry)
    return None


def wait(seconds, ready):
    end = time.time() + seconds
    while time.time() < end:
        if ready():
            return True
        time.sleep(0.3)
    return bool(ready())


def shoot(name):
    run("import", "-window", "root", f"{shots}/{name}.png")


def windows():
    """The ids of the open windows. The app is the only one that opens any."""
    return [line.split()[0] for line in run("wmctrl", "-l").stdout.splitlines()]


def pixels():
    command = ["import", "-window", "root", "-depth", "8", "rgb:-"]
    return subprocess.run(command, capture_output=True).stdout


def answers():
    """Whether the page still reacts to a key. A process that hangs while crashing keeps its last picture."""
    run("xdotool", "key", "Escape")
    time.sleep(1)
    before = pixels()
    run("xdotool", "key", "ctrl+k")
    time.sleep(3)
    after = pixels()
    run("xdotool", "key", "Escape")
    time.sleep(1)
    row = 1440 * 3
    rows = range(0, min(len(before), len(after)), row)
    return sum(before[at:at + row] != after[at:at + row] for at in rows) > 100


def check(name, passed):
    print(("ok      " if passed else "FAILED  ") + name, flush=True)
    if not passed:
        problems.append(name)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Media)
threading.Thread(target=server.serve_forever, daemon=True).start()


def start():
    started = subprocess.Popen(["dbus-run-session", app])
    opened = wait(60, lambda: page() and windows())
    time.sleep(10)
    return started, opened


running, opened = start()
shoot("1-opened")
check("the app opens", opened)

before = page()
for window in windows():
    run("wmctrl", "-i", "-a", window)
for number, (path, what) in enumerate([
    ("/tone.wav", "a sound"),
    ("/opening.mp4", "the first part of a video"),
    ("/clip.mp4", "a video"),
]):
    run("xdotool", "key", "Escape")
    run("xdotool", "key", "ctrl+t")
    time.sleep(2)
    run("xdotool", "type", "--delay", "40", f"http://127.0.0.1:{server.server_port}{path}")
    run("xdotool", "key", "Return")
    sent = wait(20, lambda: path in Media.asked)
    time.sleep(8)
    shoot(f"2-media-{number + 1}")
    check(f"a request for {what} typed into the window is sent", sent)
    check(f"showing {what} does not kill the page", page() == before and answers())

if page():
    os.kill(page(), signal.SIGKILL)
killed = page()
check("a page that died is opened again", wait(20, lambda: page() not in (None, killed)))
time.sleep(6)
shoot("3-reopened")
check("the page that was opened again can be used", answers())

for size in ["1000,700", "1400,860", "900,600", "1280,820"]:
    for window in windows():
        run("wmctrl", "-i", "-r", window, "-e", f"0,10,10,{size}")
    time.sleep(0.5)
for _ in range(20):
    for window in windows():
        run("xdotool", "windowminimize", window)
        run("wmctrl", "-i", "-a", window)
time.sleep(2)
shoot("4-resized")
check("the window survives being resized, hidden and shown again", answers())

os.kill(page(), signal.SIGKILL)
reopened = wait(20, page)
time.sleep(4)
if page():
    os.kill(page(), signal.SIGKILL)
asked = wait(20, lambda: len(windows()) > 1)
shoot("5-asked")
check("a page that dies twice in a row leads to a question", reopened and asked)
run("xdotool", "key", "Return")
check("the answer opens the page again", wait(20, lambda: page() and len(windows()) == 1))
time.sleep(6)
check("the page is usable after the answer", answers())

if page():
    os.kill(page(), signal.SIGSTOP)
for window in windows():
    run("wmctrl", "-i", "-c", window)
check("a window whose page is stuck still closes", wait(20, lambda: not windows()))
shoot("6-closed")
check("the app ends with its last window", wait(20, lambda: running.poll() is not None))

subprocess.run(["pkill", "-9", "-f", "WebKitWebProcess"])
running.kill()
sys.exit(1 if problems else 0)
