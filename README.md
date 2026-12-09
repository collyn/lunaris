<p align="center">
  <img src="client-qml/qml/icon.png" alt="Lunaris" width="128" />
</p>

<h1 align="center">Lunaris</h1>

<p align="center">
  <strong>Use your computers from anywhere, in a web browser.</strong><br />
  Free and open source. Fast enough for games.
</p>

---

Lunaris lets you see and control your computers from another computer, a
tablet or a phone. You install it once on a computer that stays on (the
**server**), add the computers you want to reach, and then open them from any
web browser.

## Install

It takes three steps. Everything you need is on the
[download page](https://github.com/collyn/lunaris/releases/latest).

### 1. Install the server

Pick one computer that is usually on: it keeps your list of computers and
your accounts.

- **Windows:** download
  [lunaris-server-installer-windows.exe](https://github.com/collyn/lunaris/releases/latest/download/lunaris-server-installer-windows.exe)
  and run it.
  At the end it opens the Lunaris page and shows your **setup code**.
- **Ubuntu or Debian:** open a terminal and paste these lines. They download
  the newest version (for a normal PC or an ARM computer such as a Raspberry
  Pi), install it, and show your **setup code**:

  ```bash
  V=$(wget -qO- https://api.github.com/repos/collyn/lunaris/releases/latest | grep -o '"tag_name": *"v[0-9.]*' | grep -o '[0-9.]*$')
  wget -O /tmp/lunaris-server.deb "https://github.com/collyn/lunaris/releases/download/v$V/lunaris-server_${V}_$(dpkg --print-architecture).deb"
  sudo apt install -y /tmp/lunaris-server.deb
  sudo cat /var/lib/lunaris/setup_code.txt
  ```

  Later updates: **Administration → Server → Update now** on the Lunaris page.

Other systems (other Linux, macOS, Docker): see
[Installing the server](docs/server.md).

### 2. Create your account

On the server, open **http://localhost:8090** in a browser. From another
computer at home, use the server's address instead, for example
`http://192.168.1.20:8090`.

Type the setup code, then choose your name and password. That's your
administrator account.

### 3. Add your computers

On the Lunaris page, press **Add computer**. It gives you a link.

Open that link **on the computer you want to control** and run what it
downloads:

- **Windows:** the installer does everything.
- **Mac or Linux:** the page tells you what to do.

A minute later the computer shows up in your list.

## Use it

Open the Lunaris page from any browser and press **Connect** on a computer.

- **From outside your home or office:** go to
  **Administration → Remote access** and press **Turn on remote access**.
  A guide walks you through it. You get your own web address that works from
  anywhere, with nothing to change on your router.
- **On a phone or tablet:** open the same page. Touch works as a mouse, and
  the bar at the bottom has the keyboard and the other controls.
- **For games:** **Open in the Lunaris app** (under the arrow next to
  **Connect**, or in the **⋯** menu) uses a small app with the lowest delay. Get
  `lunaris-client` from the [download page](https://github.com/collyn/lunaris/releases/latest).

## What it can do

- Control a computer's screen, mouse and keyboard, with sound.
- Share the clipboard and send files both ways.
- Choose which screen to see when a computer has several.
- Let several people use one computer at once, each with their own mouse.
- Reach RustDesk, Sunshine, RDP and VNC computers from the same list.
- Wake a computer that is off (Wake-on-LAN), and invite someone with a link.
- Keep it safe: passwords, two-step sign-in, and encrypted connections.

## Need help?

- [Installing the server](docs/server.md): every way to install it, settings,
  backups, updates.
- [Installing the agent](docs/agent.md): the program on the computers you
  control, its commands, connecting without a server.
- [Developing Lunaris](docs/development.md): how it is built, and running it
  from source.
- Something wrong? [Open an issue](https://github.com/collyn/lunaris/issues).

## Thanks

Lunaris builds on excellent open-source projects:

- **[RustDesk](https://rustdesk.com/)** — Inspiration for the device management model and user experience. Lunaris's RustDesk connector ports parts of RustDesk 1.5.3 (AGPL-3.0): its wire protocol (`agent/proto/rustdesk/message.proto`), file transfer and quality-of-service logic.
- **[Sunshine](https://github.com/LizardByte/Sunshine)** (GPL-3.0) — The Windows screen capture, encoding, input and service code of Lunaris and lunaris-media are ports of Sunshine's.
- **[Moonlight](https://github.com/moonlight-stream)** (moonlight-common-c, moonlight-qt; GPL-3.0) — The Sunshine connector ports their GameStream client code.

## License

Lunaris is licensed under the **GNU Affero General Public License v3.0 or later** (`AGPL-3.0-or-later`) — see [LICENSE](LICENSE).
In short: you may use, study, change and share it, also commercially; whoever distributes it, changed or not, or lets people use a changed version over a network (for example a hosted Lunaris server), must offer them its complete source code under the same licence.

Code ported from Sunshine and Moonlight (GPL-3.0) keeps its licence; GPL-3.0 §13 and AGPL-3.0 §13 let the two be combined in one work.

Earlier releases: MIT up to the move to the GPL, then `GPL-3.0-or-later` up to 0.8.10; each keeps the licence it was published under.

The name "Lunaris" and its logo are not covered by the licence: see [TRADEMARKS.md](TRADEMARKS.md).

Prebuilt packages bundle third-party components (Qt, FFmpeg, x264, …); see
[`scripts/packaging/THIRD-PARTY-NOTICES.md`](scripts/packaging/THIRD-PARTY-NOTICES.md).
