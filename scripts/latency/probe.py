#!/usr/bin/env python3
"""Latency probe for the streamed host.

Shows a full-screen window that flips between black and white on every key
press (auto-repeat ignored) or mouse click. Run it on the host, on the monitor
the stream captures; run measure.py on the client to time key -> photon.

    python3 probe.py [--screen DP-2]      # no key quits (keys reach it through the stream): kill it
"""
import argparse
import sys
import time

from PyQt6.QtCore import Qt
from PyQt6.QtGui import QColor, QPainter
from PyQt6.QtWidgets import QApplication, QWidget


class Probe(QWidget):
    def __init__(self, square=0):
        super().__init__()
        # 0: the whole window flips; N: only an N x N square in the middle
        # (on mid grey), a small change for the encoder.
        self.square = square
        self.white = False
        self.flips = 0
        self.setCursor(Qt.CursorShape.BlankCursor)
        self.setAttribute(Qt.WidgetAttribute.WA_OpaquePaintEvent)

    def flip(self):
        self.white = not self.white
        self.flips += 1
        print(f"{time.time():.3f} flip {self.flips} {'white' if self.white else 'black'}", file=sys.stderr, flush=True)
        self.repaint()  # paint now, not at the next event-loop pass
        # Painted and handed to the window system: what follows is the compositor's.
        print(f"{time.time():.3f} painted {self.flips}", file=sys.stderr, flush=True)

    def keyPressEvent(self, e):
        if e.isAutoRepeat():
            print(f"{time.time():.3f} autorepeat ignored", file=sys.stderr, flush=True)
            return
        self.flip()

    def mousePressEvent(self, e):
        self.flip()

    def paintEvent(self, e):
        p = QPainter(self)
        colour = QColor(255, 255, 255) if self.white else QColor(0, 0, 0)
        if not self.square:
            p.fillRect(self.rect(), colour)
            return
        p.fillRect(self.rect(), QColor(128, 128, 128))
        r = self.rect()
        p.fillRect(r.center().x() - self.square // 2, r.center().y() - self.square // 2,
                   self.square, self.square, colour)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--screen", default=None,
                    help="screen name (e.g. DP-2) or index (default: primary); the order of indexes can change")
    ap.add_argument("--square", type=int, default=0,
                    help="flip only an N x N square in the middle (default: the whole screen)")
    args = ap.parse_args()
    app = QApplication(sys.argv)
    screens = app.screens()
    for i, s in enumerate(screens):
        g = s.geometry()
        print(f"screen {i}: {s.name()} {g.width()}x{g.height()}+{g.x()}+{g.y()}", file=sys.stderr)
    w = Probe(args.square)
    if args.screen is None:
        screen = app.primaryScreen()
    elif args.screen.isdigit():
        screen = screens[int(args.screen)]
    else:
        screen = next((s for s in screens if s.name() == args.screen), None)
        if screen is None:
            sys.exit(f"no screen named {args.screen}")
    w.setScreen(screen)
    w.setGeometry(screen.geometry())
    w.showFullScreen()
    w.activateWindow()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
