#!/usr/bin/env python3
"""e2e.py — boot the DraftCraft image, open the window, draw a line, and check the pixels.

Everything the port claims about *running* is checked here instead of by eye: start QEMU with the built kernel and
disk, wait for WindowServer, type the app's command into the session's terminal over QMP (`sendkey`), screenshot the
framebuffer over QMP (`screendump`), and assert that

  1. the ribbon is there (a large block of the application bar's colour), and
  2. the drawing is there (thousands of canvas-background pixels, a colour the desktop does not use), and
  3. input reaches the engine: after `LINE` and two clicks, pixels *along the drawn segment* that were background
     before are bright now.

    ports/serenity/e2e.py --disk /media/BNG/serenity-build/disk-draftcraft.ext2 \
                          --kernel ~/cadcraft-port/serenity/Build/x86_64clang/Kernel/Kernel \
                          [--shot os-draftcraft-e2e.png] [--keep]

Exit code 0 = all three checks passed; 1 = one failed (with the serial log path printed).

Why the terminal and not a SystemServer service entry: a service spawned with `User=anon` gets no supplementary groups,
so it cannot connect to WindowServer (`EACCES`); a session launch can (measured in the CadCraft port, OS-BUILD.md).
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time

# the theme's colours (crates/serenity-gui/src/lib.rs): canvas 0xFF1E1E1E, application bar 0xFF2B2B2B
CANVAS = (30, 30, 30)
# the ribbon body / the docked palette's background (crates/serenity-gui/src/lib.rs Theme::ribbon)
RIBBON = (51, 51, 51)
BAR = (43, 43, 43)
# the sample's canvas on a 1024x768 desktop, in guest pixels
P1 = (300, 400)
P2 = (560, 470)


def qmp_connect(path, timeout=30.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            s.connect(path)
            f0 = s.makefile("rwb")
            f0.readline()  # greeting
            return s, f0
        except OSError:
            time.sleep(0.2)
    raise SystemExit(f"e2e: QMP socket {path} never appeared")


def qmp_cmd(f, obj):
    f.write((json.dumps(obj) + "\n").encode())
    f.flush()
    while True:
        line = f.readline()
        if not line:
            raise SystemExit("e2e: QMP closed")
        d = json.loads(line.decode().strip())
        if "return" in d or "error" in d:
            return d


def hmp(f, command):
    return qmp_cmd(f, {"execute": "human-monitor-command", "arguments": {"command-line": command}})


KEYS = {" ": "spc", "/": "slash", "-": "minus", ".": "dot", ",": "comma", ":": "shift-semicolon", "=": "equal"}


def type_text(f, text, pause=0.03):
    """Type `text` with HMP `sendkey`. Its key names are *qcodes*: lowercase letters only, and an uppercase letter
    needs `shift-`. Sending `sendkey L` is silently dropped (measured: the launch command's lowercase text arrived and
    `LINE` did not, which reads as "the app ignores the keyboard")."""
    for ch in text:
        if ch.isalpha() and ch.isupper():
            hmp(f, "sendkey shift-" + ch.lower())
        elif ch.isalpha():
            hmp(f, "sendkey " + ch.lower())
        else:
            hmp(f, "sendkey " + KEYS.get(ch, ch))
        time.sleep(pause)
    hmp(f, "sendkey ret")


def key(f, name):
    hmp(f, "sendkey " + name)


def abs_click(f, px, py, width=1024, height=768):
    """A click at a screen pixel through the guest's absolute pointer (the vmmouse): `sendkey` cannot press a mouse
    button, and a relative `mouse_move` depends on where the pointer already was."""
    ax = int(px * 0x7FFF / max(width - 1, 1))
    ay = int(py * 0x7FFF / max(height - 1, 1))
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [
        {"type": "abs", "data": {"axis": "x", "value": ax}},
        {"type": "abs", "data": {"axis": "y", "value": ay}},
    ]}})
    time.sleep(0.12)
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [{"type": "btn", "data": {"down": True, "button": "left"}}]}})
    time.sleep(0.08)
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [{"type": "btn", "data": {"down": False, "button": "left"}}]}})


def abs_move(f, px, py, width=1024, height=768):
    """Move the absolute pointer without pressing a button (the rubber band follows it)."""
    ax = int(px * 0x7FFF / max(width - 1, 1))
    ay = int(py * 0x7FFF / max(height - 1, 1))
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [
        {"type": "abs", "data": {"axis": "x", "value": ax}},
        {"type": "abs", "data": {"axis": "y", "value": ay}},
    ]}})


def screenshot(f, path):
    qmp_cmd(f, {"execute": "screendump", "arguments": {"filename": path}})


def read_ppm(path):
    """(width, height, RGB bytes) of a binary PPM (QEMU's screendump writes P6)."""
    with open(path, "rb") as fh:
        data = fh.read()
    if not data.startswith(b"P6"):
        raise SystemExit(f"e2e: {path} is not a P6 PPM")
    parts, idx = [], 2
    while len(parts) < 3:
        while data[idx : idx + 1].isspace():
            idx += 1
        start = idx
        while not data[idx : idx + 1].isspace():
            idx += 1
        parts.append(int(data[start:idx]))
    idx += 1
    w, h, _ = parts
    return w, h, data[idx : idx + w * 3 * h]


def count(px, w, h, colour, step=7):
    n = 0
    for y in range(0, h, step):
        for x in range(0, w, step):
            i = (y * w + x) * 3
            if (px[i], px[i + 1], px[i + 2]) == colour:
                n += 1
    return n


def pixel(px, w, x, y):
    i = (y * w + x) * 3
    return px[i], px[i + 1], px[i + 2]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--disk", required=True)
    ap.add_argument("--kernel", required=True)
    ap.add_argument("--shot", default="os-draftcraft-e2e.png")
    ap.add_argument("--keep", action="store_true", help="leave QEMU running for inspection")
    ap.add_argument("--boot-timeout", type=float, default=150.0)
    ap.add_argument("--settle", type=float, default=14.0, help="seconds for the window to paint")
    args = ap.parse_args()

    tmp = tempfile.mkdtemp(prefix="draftcraft-e2e-")
    serial = os.path.join(tmp, "serial.log")
    qmp = os.path.join(tmp, "qmp.sock")
    before = os.path.join(tmp, "before.ppm")
    after = os.path.join(tmp, "after.ppm")

    qemu = [
        "qemu-system-x86_64", "-machine", "q35", "-enable-kvm", "-cpu", "host", "-m", "2G", "-smp", "2",
        "-kernel", args.kernel,
        "-append", "root=nvme0:1:0 serial_debug",
        "-drive", f"file={args.disk},if=none,format=raw,id=boot-drive",
        "-device", "i82801b11-bridge,id=bridge4",
        "-device", "nvme,serial=deadbeef,drive=boot-drive,bus=bridge4,logical_block_size=4096,physical_block_size=4096",
        "-vga", "std", "-display", "none", "-vnc", "127.0.0.1:91",
        "-serial", f"file:{serial}",
        "-qmp", f"unix:{qmp},server,nowait",
        "-no-reboot",
    ]
    print("e2e: booting", args.disk)
    proc = subprocess.Popen(qemu)
    try:
        deadline = time.time() + args.boot_timeout
        while time.time() < deadline:
            if os.path.exists(serial):
                text = open(serial, "rb").read().decode("utf-8", "replace")
                if "Entering WindowServer main loop" in text:
                    break
                if "PANIC" in text:
                    print("e2e: kernel panic during boot", file=sys.stderr)
                    return 1
            time.sleep(1)
        else:
            print(f"e2e: WindowServer did not start in {args.boot_timeout}s (serial: {serial})", file=sys.stderr)
            return 1

        time.sleep(6)  # the user session (terminal, taskbar) comes up just after WindowServer
        sock, f = qmp_connect(qmp)
        qmp_cmd(f, {"execute": "qmp_capabilities"})
        time.sleep(2)

        print("e2e: opening the sample drawing")
        # the terminal already has the keyboard on a fresh session; one click makes sure
        abs_click(f, 320, 200)
        time.sleep(0.4)
        type_text(f, "/bin/draftcraft-serenity --sample --layers")
        time.sleep(args.settle)

        screenshot(f, before)
        w, h, px = read_ppm(before)
        canvas = count(px, w, h, CANVAS)
        bar = count(px, w, h, BAR)
        print(f"e2e: {w}x{h}, {canvas} canvas pixels, {bar} application-bar pixels")
        if canvas < 200:
            print("e2e: FAIL - the drawing surface did not paint (no canvas pixels)", file=sys.stderr)
            print(f"e2e: serial: {serial}", file=sys.stderr)
            return 1
        if bar < 100:
            print("e2e: FAIL - the ribbon did not paint (no application-bar pixels)", file=sys.stderr)
            print(f"e2e: serial: {serial}", file=sys.stderr)
            return 1
        dock = count(px, w, h, RIBBON)
        print(f"e2e: {dock} docked-palette pixels (--layers)")
        if dock < 300:
            print("e2e: FAIL - the layers palette did not dock", file=sys.stderr)
            return 1

        # draw a line: click the canvas once so the window owns the keyboard (a fresh window can open behind the
        # terminal's focus; measured: keystrokes at 14 s were lost, the same keys 3 minutes later worked), then type
        # LINE, click two points, Enter
        print("e2e: drawing a line")
        abs_click(f, 512, 600)
        time.sleep(0.6)
        type_text(f, "LINE")
        time.sleep(0.5)
        abs_click(f, *P1)
        time.sleep(0.5)
        # between the clicks the rubber band follows the pointer: capture it, then place the second point
        abs_move(f, *P2)
        time.sleep(0.8)
        band = os.path.join(tmp, "band.ppm")
        screenshot(f, band)
        wb, hb, pxb = read_ppm(band)
        band_pixels = 0
        for t in range(0, 101):
            x = int(P1[0] + (P2[0] - P1[0]) * t / 100)
            y = int(P1[1] + (P2[1] - P1[1]) * t / 100)
            if 0 <= x < wb and 0 <= y < hb and pixel(pxb, wb, x, y) != CANVAS:
                band_pixels += 1
        print(f"e2e: {band_pixels}/101 samples along the dragged segment show the rubber band")
        if band_pixels < 10:
            print("e2e: FAIL - no rubber band while the command runs", file=sys.stderr)
            return 1
        abs_click(f, *P2)
        time.sleep(0.5)
        key(f, "ret")
        time.sleep(2.0)

        screenshot(f, after)
        w2, h2, px2 = read_ppm(after)
        if (w2, h2) != (w, h):
            print(f"e2e: FAIL - the screen changed size {w}x{h} -> {w2}x{h2}", file=sys.stderr)
            return 1
        drawn = 0
        samples = 0
        for t in range(0, 101):
            x = int(P1[0] + (P2[0] - P1[0]) * t / 100)
            y = int(P1[1] + (P2[1] - P1[1]) * t / 100)
            if not (0 <= x < w and 0 <= y < h):
                continue
            samples += 1
            b = pixel(px, w, x, y)
            a = pixel(px2, w, x, y)
            # the segment was background and is bright now: the line the engine added
            if b == CANVAS and sum(a) > 3 * 150:
                drawn += 1
        print(f"e2e: {drawn}/{samples} samples along the segment turned from background to ink")
        if drawn < 10:
            print("e2e: FAIL - no line appeared where the clicks put it", file=sys.stderr)
            print(f"e2e: serial: {serial}", file=sys.stderr)
            return 1

        # the application menu drops down over the drawing
        print("e2e: opening the application menu")
        abs_click(f, 17, 17)
        time.sleep(1.0)
        menu_shot = os.path.join(tmp, "menu.ppm")
        screenshot(f, menu_shot)
        wm, hm, pxm = read_ppm(menu_shot)
        face = count(pxm, wm, hm, (60, 60, 60))
        print(f"e2e: {face} dropdown-face pixels with the application menu open")
        if face < 200:
            print("e2e: FAIL - the application menu did not drop down", file=sys.stderr)
            return 1
        key(f, "esc")
        time.sleep(0.5)

        subprocess.run(["cp", after, args.shot], check=False)
        print(f"e2e: PASS - ribbon, drawing, input and the application menu work -> {args.shot}")
        return 0
    finally:
        if not args.keep:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
            shutil.rmtree(tmp, ignore_errors=True)
        else:
            print(f"e2e: QEMU left running, QMP {qmp}, serial {serial}")


if __name__ == "__main__":
    sys.exit(main())
