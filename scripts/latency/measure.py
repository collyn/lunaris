#!/usr/bin/env python3
"""Key -> photon latency on an X11 client, against probe.py on the host.

Injects a key with XTest into the focused window (the stream: web or native
client), then polls the screen until the probe's black/white flip shows up.
Only needs libX11 and libXtst (ctypes), no extra packages.

    DISPLAY=:0 python3 measure.py --label web [-n 60] [--key space]

Measured: client input -> host -> probe repaint -> capture -> encode ->
network -> decode -> client render/composite, read back from the X server.
Not measured: the panel's scan-out and response time (same for every client).
"""
import argparse
import ctypes as C
import json
import random
import statistics
import sys
import time

x11 = C.CDLL("libX11.so.6")
xtst = C.CDLL("libXtst.so.6")


class XImage(C.Structure):
    _fields_ = [
        ("width", C.c_int), ("height", C.c_int), ("xoffset", C.c_int), ("format", C.c_int),
        ("data", C.c_void_p), ("byte_order", C.c_int), ("bitmap_unit", C.c_int),
        ("bitmap_bit_order", C.c_int), ("bitmap_pad", C.c_int), ("depth", C.c_int),
        ("bytes_per_line", C.c_int), ("bits_per_pixel", C.c_int),
        ("red_mask", C.c_ulong), ("green_mask", C.c_ulong), ("blue_mask", C.c_ulong),
        ("obdata", C.c_void_p),
        ("create_image", C.c_void_p), ("destroy_image", C.CFUNCTYPE(C.c_int, C.c_void_p)),
        ("get_pixel", C.c_void_p), ("put_pixel", C.c_void_p), ("sub_image", C.c_void_p),
        ("add_pixel", C.c_void_p),
    ]


x11.XOpenDisplay.restype = C.c_void_p
x11.XOpenDisplay.argtypes = [C.c_char_p]
x11.XDefaultRootWindow.restype = C.c_ulong
x11.XDefaultRootWindow.argtypes = [C.c_void_p]
x11.XGetImage.restype = C.POINTER(XImage)
x11.XGetImage.argtypes = [C.c_void_p, C.c_ulong, C.c_int, C.c_int, C.c_uint, C.c_uint, C.c_ulong, C.c_int]
x11.XStringToKeysym.restype = C.c_ulong
x11.XStringToKeysym.argtypes = [C.c_char_p]
x11.XKeysymToKeycode.restype = C.c_ubyte
x11.XKeysymToKeycode.argtypes = [C.c_void_p, C.c_ulong]
x11.XFlush.argtypes = [C.c_void_p]
x11.XDisplayWidth.argtypes = [C.c_void_p, C.c_int]
x11.XDisplayHeight.argtypes = [C.c_void_p, C.c_int]
xtst.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
xtst.XTestFakeMotionEvent.argtypes = [C.c_void_p, C.c_int, C.c_int, C.c_int, C.c_ulong]
xtst.XTestFakeButtonEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]

ALL_PLANES = 0xFFFFFFFF
Z_PIXMAP = 2


class Screen:
    def __init__(self):
        self.dpy = x11.XOpenDisplay(None)
        if not self.dpy:
            sys.exit("cannot open the X display (set DISPLAY, and XAUTHORITY if needed)")
        self.root = x11.XDefaultRootWindow(self.dpy)
        self.w = x11.XDisplayWidth(self.dpy, 0)
        self.h = x11.XDisplayHeight(self.dpy, 0)

    def grab(self, x, y, w, h):
        """Returns (bytes, bytes_per_line, bytes_per_pixel)."""
        img = x11.XGetImage(self.dpy, self.root, x, y, w, h, ALL_PLANES, Z_PIXMAP)
        if not img:
            sys.exit("XGetImage failed")
        im = img.contents
        bpp = im.bits_per_pixel // 8
        buf = C.string_at(im.data, im.bytes_per_line * im.height)
        stride = im.bytes_per_line
        im.destroy_image(C.cast(img, C.c_void_p))
        return buf, stride, bpp

    def level(self, x, y, size):
        """Mean of the colour channels in a size x size box: 0 black .. 255 white."""
        buf, stride, bpp = self.grab(x, y, size, size)
        total = 0
        for row in range(size):
            line = buf[row * stride: row * stride + size * bpp]
            for px in range(0, len(line), bpp):
                total += line[px] + line[px + 1] + line[px + 2]
        return total / (size * size * 3)

    def click_center(self):
        """A left click in the middle of the screen: through the stream it
        flips the probe and gives it the host's keyboard focus (a window
        manager may not focus a new window while someone works elsewhere)."""
        # Move away and back: a client sends the pointer only when it moves,
        # and the host's pointer may be on another monitor.
        for dx in (60, 30, 0):
            xtst.XTestFakeMotionEvent(self.dpy, -1, self.w // 2 + dx, self.h // 2 + dx, 0)
            x11.XFlush(self.dpy)
            time.sleep(0.1)
        time.sleep(0.2)
        xtst.XTestFakeButtonEvent(self.dpy, 1, 1, 0)
        xtst.XTestFakeButtonEvent(self.dpy, 1, 0, 0)
        x11.XFlush(self.dpy)

    def key(self, keycode):
        xtst.XTestFakeKeyEvent(self.dpy, keycode, 1, 0)
        xtst.XTestFakeKeyEvent(self.dpy, keycode, 0, 0)
        x11.XFlush(self.dpy)


def grid_levels(scr, step=16):
    buf, stride, bpp = scr.grab(0, 0, scr.w, scr.h)
    out = {}
    for y in range(step // 2, scr.h, step):
        for x in range(step // 2, scr.w, step):
            o = y * stride + x * bpp
            out[(x, y)] = (buf[o] + buf[o + 1] + buf[o + 2]) / 3
    return out


def calibrate(scr, keycode, size):
    """Flip the probe once (a click, which also focuses it) and find where on
    this screen it shows."""
    before = grid_levels(scr)
    scr.click_center()
    time.sleep(1.0)
    after = grid_levels(scr)
    # Only a black <-> white flip counts: anything else changing (a lock
    # screen coming up, a notification) must not start key presses.
    changed = [p for p in before
               if min(before[p], after[p]) < 40 and max(before[p], after[p]) > 215]
    if len(changed) < 4:
        sys.exit("the probe did not flip on screen: is probe.py running on the streamed "
                 "monitor and is the stream window focused?")
    cx = sum(p[0] for p in changed) / len(changed)
    cy = sum(p[1] for p in changed) / len(changed)
    x, y = min(changed, key=lambda p: (p[0] - cx) ** 2 + (p[1] - cy) ** 2)
    x = max(0, min(scr.w - size, x - size // 2))
    y = max(0, min(scr.h - size, y - size // 2))
    print(f"probe found: {len(changed)} changed cells, sampling {size}x{size} at {x},{y}",
          file=sys.stderr)
    return x, y


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--label", default="run")
    ap.add_argument("-n", type=int, default=60, help="samples")
    ap.add_argument("--key", default="space", help="X keysym name to inject")
    ap.add_argument("--box", type=int, default=8, help="sample box size in pixels")
    ap.add_argument("--delay", type=float, default=3.0, help="seconds before starting")
    ap.add_argument("--timeout", type=float, default=1.0)
    args = ap.parse_args()

    scr = Screen()
    keycode = x11.XKeysymToKeycode(scr.dpy, x11.XStringToKeysym(args.key.encode()))
    if not keycode:
        sys.exit(f"unknown key {args.key}")
    print(f"starting in {args.delay:.0f}s: focus the stream window (full screen)", file=sys.stderr)
    time.sleep(args.delay)

    x, y = calibrate(scr, keycode, args.box)
    samples, timeouts, streak = [], 0, 0
    for i in range(args.n):
        time.sleep(random.uniform(0.25, 0.6))  # random phase against vsync/frame timing
        start_level = scr.level(x, y, args.box)
        target_white = start_level < 128
        t0 = time.perf_counter()
        scr.key(keycode)
        deadline = t0 + args.timeout
        hit = None
        while True:
            lv = scr.level(x, y, args.box)
            now = time.perf_counter()
            if (lv > 160) if target_white else (lv < 96):
                hit = now
                break
            if now > deadline:
                break
        if hit is None:
            timeouts += 1
            streak += 1
            if streak >= 3:
                print("3 timeouts in a row: the probe lost focus on the host; stopping",
                      file=sys.stderr)
                break
            print(f"{i + 1:3d}: timeout (key at {time.time() - (time.perf_counter() - t0):.3f}, "
                  f"level {start_level:.0f} -> {scr.level(x, y, args.box):.0f})", file=sys.stderr)
            time.sleep(0.5)
            continue
        streak = 0
        ms = (hit - t0) * 1000
        samples.append(ms)
        print(f"{i + 1:3d}: {ms:6.1f} ms (key at {time.time() - (time.perf_counter() - t0):.3f})",
              file=sys.stderr)

    if not samples:
        sys.exit("no samples")
    s = sorted(samples)
    res = {
        "label": args.label,
        "n": len(s),
        "timeouts": timeouts,
        "min": round(s[0], 1),
        "median": round(statistics.median(s), 1),
        "mean": round(statistics.fmean(s), 1),
        "p95": round(s[min(len(s) - 1, int(len(s) * 0.95))], 1),
        "max": round(s[-1], 1),
        "stdev": round(statistics.pstdev(s), 1),
    }
    print(json.dumps(res))


if __name__ == "__main__":
    main()
