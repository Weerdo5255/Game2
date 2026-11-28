#!/usr/bin/env python3
"""Check of editing a place from inside it (--edit-world) with nobody at the
keyboard: starts the game on a virtual display, presses keys and the mouse
as a person would (through the X server's XTEST extension), and reads back
the place it saves in the story's world folder.

    cargo build --features world3d && python3 tools/world_edit_check.py

Needs Xvfb, libXtst and Mesa's software Vulkan (lavapipe), as
tools/world3d_shots.sh does. BSAS_EXE names another build to try.
It covers the desktop controls only: a headset's are unit-tested, and
otherwise untried without one.
"""
import ctypes
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXE = os.environ.get("BSAS_EXE", os.path.join(ROOT, "target", "debug", "below-stairs"))
failures = []


def check(what, ok, detail=""):
    print(("ok: " if ok else "FAIL: ") + what + ("" if ok or not detail else "  (" + str(detail) + ")"))
    if not ok:
        failures.append(what)


class Keyboard:
    """Keys and mouse buttons pressed through XTEST, as if by hand."""

    def __init__(self, display):
        self.x = ctypes.CDLL("libX11.so.6")
        self.t = ctypes.CDLL("libXtst.so.6")
        self.x.XOpenDisplay.restype = ctypes.c_void_p
        self.x.XOpenDisplay.argtypes = [ctypes.c_char_p]
        self.x.XStringToKeysym.restype = ctypes.c_ulong
        self.x.XStringToKeysym.argtypes = [ctypes.c_char_p]
        self.x.XKeysymToKeycode.restype = ctypes.c_ubyte
        self.x.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
        self.x.XFlush.argtypes = [ctypes.c_void_p]
        for name in ("XTestFakeKeyEvent", "XTestFakeButtonEvent"):
            getattr(self.t, name).argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
        self.t.XTestFakeMotionEvent.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong]
        self.d = self.x.XOpenDisplay(display.encode())
        if not self.d:
            raise RuntimeError("cannot open the display " + display)

    def code(self, key):
        return self.x.XKeysymToKeycode(self.d, self.x.XStringToKeysym(key.encode()))

    def key(self, key, down):
        self.t.XTestFakeKeyEvent(self.d, self.code(key), 1 if down else 0, 0)
        self.x.XFlush(self.d)

    def tap(self, *keys, hold=0.35):
        """Press keys together (Control_L, s) and let go: held long enough for a slow renderer to see."""
        for k in keys:
            self.key(k, True)
        time.sleep(hold)
        for k in reversed(keys):
            self.key(k, False)
        time.sleep(0.3)

    def button(self, down):
        self.t.XTestFakeButtonEvent(self.d, 1, 1 if down else 0, 0)
        self.x.XFlush(self.d)

    def move(self, x, y):
        self.t.XTestFakeMotionEvent(self.d, -1, x, y, 0)
        self.x.XFlush(self.d)

    def focus(self, w, h, wait=60):
        """Find the game's window by its size and give it the keyboard (there is no
        window manager to do that), with the pointer in its middle. True if found."""
        x, U, I, W = self.x, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong
        x.XDefaultRootWindow.restype = W
        x.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
        x.XQueryTree.argtypes = [ctypes.c_void_p, W, ctypes.POINTER(W), ctypes.POINTER(W), ctypes.POINTER(ctypes.POINTER(W)), ctypes.POINTER(U)]
        x.XGetGeometry.argtypes = [ctypes.c_void_p, W, ctypes.POINTER(W), ctypes.POINTER(I), ctypes.POINTER(I), ctypes.POINTER(U), ctypes.POINTER(U), ctypes.POINTER(U), ctypes.POINTER(U)]
        x.XSetInputFocus.argtypes = [ctypes.c_void_p, W, I, W]
        x.XRaiseWindow.argtypes = [ctypes.c_void_p, W]
        x.XFree.argtypes = [ctypes.c_void_p]
        root = x.XDefaultRootWindow(self.d)
        end = time.time() + wait
        while time.time() < end:
            r, parent, kids, count = W(), W(), ctypes.POINTER(W)(), U()
            if x.XQueryTree(self.d, root, ctypes.byref(r), ctypes.byref(parent), ctypes.byref(kids), ctypes.byref(count)):
                found = None
                for i in range(count.value):
                    gx, gy, gw, gh, b, depth = I(), I(), U(), U(), U(), U()
                    x.XGetGeometry(self.d, kids[i], ctypes.byref(r), ctypes.byref(gx), ctypes.byref(gy), ctypes.byref(gw), ctypes.byref(gh), ctypes.byref(b), ctypes.byref(depth))
                    if (gw.value, gh.value) == (w, h):
                        found = (kids[i], gx.value, gy.value)
                if count.value:
                    x.XFree(kids)
                if found:
                    win, gx, gy = found
                    x.XRaiseWindow(self.d, win)
                    x.XSetInputFocus(self.d, win, 1, 0)
                    self.move(gx + w // 2, gy + h // 2)
                    return True
            time.sleep(0.5)
        return False


def free_display():
    for n in range(91, 140):
        if not os.path.exists("/tmp/.X11-unix/X%d" % n) and not os.path.exists("/tmp/.X%d-lock" % n):
            return n
    raise RuntimeError("no free display number")


def on_grid(v, step=0.5):
    return abs(v / step - round(v / step)) < 1e-3


def main():
    if not os.path.exists(EXE):
        print("FAIL: no build at " + EXE + " (cargo build --features world3d)")
        return 1
    tmp = tempfile.mkdtemp(prefix="bsas_edit_")
    n = free_display()
    xvfb = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0", "1280x800x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    game = None
    try:
        for _ in range(100):
            if os.path.exists("/tmp/.X11-unix/X%d" % n):
                break
            time.sleep(0.1)
        story = os.path.join(tmp, "story.txt")
        shutil.copy(os.path.join(ROOT, "assets", "story.txt"), story)
        saved = os.path.join(tmp, "world", "pantry.json")
        env = dict(os.environ, DISPLAY=":%d" % n)
        log = open(os.path.join(tmp, "game.log"), "w")
        game = subprocess.Popen([EXE, "--story", story, "--edit-world", "pantry", "--silent", "--window", "960x540"], cwd=tmp, env=env, stdout=log, stderr=subprocess.STDOUT)
        kb = Keyboard(":%d" % n)
        check("the game's window opens", kb.focus(960, 540))

        def read():
            with open(saved) as f:
                return json.load(f)

        def save_and_read(before):
            """Ctrl+S, then the place as written (waiting for it to change from `before`)."""
            for _ in range(80):
                kb.tap("Control_L", "s")
                if os.path.exists(saved):
                    now = read()
                    if now != before:
                        return now
                time.sleep(0.5)
            return before

        # Ctrl+S with nothing changed: the game's own pantry, saved as the story's (and a sign it is ready)
        base = save_and_read(None)
        check("Ctrl+S saves the place as the story's world/pantry.json", base is not None and len(base.get("parts", [])) > 5)
        if base is None:
            return 1
        check("no temporary file is left beside it", not os.path.exists(saved + ".tmp"))
        with open(saved) as f:
            check("written on one line, as the browser editor writes it", f.read().count("\n") == 1)
        floor = base["spawn"][1]

        # 1: a box, standing on the floor where the crosshair aims, on the half-metre grid
        kb.tap("1")
        added = save_and_read(base)
        new = added["parts"][-1] if len(added["parts"]) == len(base["parts"]) + 1 else None
        check("1 adds a box where you aim", new is not None and new["shape"] == "box", added["parts"][-1:])
        if new:
            check("standing on the floor", abs(new["at"][1] - (floor + new["size"][1] / 2)) < 1e-3, new["at"])
            check("on the grid across the floor", on_grid(new["at"][0]) and on_grid(new["at"][2]), new["at"])

        # hold the left button on what the crosshair points at, turn (E) to carry it round, let go
        kb.button(True)
        time.sleep(0.8)
        kb.key("e", True)
        time.sleep(0.6)
        kb.key("e", False)
        time.sleep(0.8)
        kb.button(False)
        time.sleep(0.5)
        carried = save_and_read(added)
        moved = [i for i, (a, b) in enumerate(zip(added["parts"], carried["parts"])) if a != b]
        check("carrying moves exactly one part", len(moved) == 1 and len(carried["parts"]) == len(added["parts"]), moved)
        if len(moved) == 1:
            p, was = carried["parts"][moved[0]], added["parts"][moved[0]]
            check("it went where it was carried, onto the grid", p["at"] != was["at"] and on_grid(p["at"][0]) and on_grid(p["at"][2]), (was["at"], p["at"]))
            check("its size is untouched", p["size"] == was["size"])

        # undo puts it back
        kb.tap("Control_L", "z")
        undone = save_and_read(carried)
        check("Ctrl+Z undoes the carrying", undone == added)

        # Delete takes away what the crosshair points at; Ctrl+Z brings it back
        kb.tap("Delete")
        fewer = save_and_read(undone)
        check("Delete takes a part away", len(fewer["parts"]) == len(added["parts"]) - 1)
        kb.tap("Control_L", "z")
        check("and Ctrl+Z brings it back", save_and_read(fewer) == added)

        # with nothing unsaved, Esc leaves
        kb.tap("Escape")
        try:
            code = game.wait(timeout=30)
        except subprocess.TimeoutExpired:
            code = None
        check("Esc leaves (nothing unsaved)", code == 0, code)
        return 1 if failures else 0
    finally:
        if game and game.poll() is None:
            game.kill()
        xvfb.kill()
        if failures:
            print("log: " + os.path.join(tmp, "game.log"))
        else:
            shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
