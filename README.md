<p align="center">
  <img src="client-qml/qml/icon.png" alt="Lunaris" width="128" />
</p>

<h1 align="center">Lunaris</h1>

<p align="center">
  <strong>Use your computers from anywhere, in an app or a web browser.</strong><br />
  Free and open source. Fast enough for games.
</p>

<p align="center">
  <a href="https://github.com/collyn/lunaris/releases/latest"><strong>Download</strong></a> ·
  Windows · Mac · Linux
</p>

<p align="center">
  <img src="docs/images/app-session.webp" alt="The Lunaris app with two computers open in tabs" width="900" />
</p>

---

Lunaris lets you see and control a computer from another computer, a tablet or
a phone. Install the app on both computers, type the other one's **ID** and
**password**, and you are in. No account is needed.

Have several computers, or a team? Add a **server of your own**: it keeps the
list of your computers and the accounts of the people who may use them.

## Connect to a computer

1. **Install Lunaris on both computers** from the
   **[download page](https://github.com/collyn/lunaris/releases/latest)**: the
   first table has one file for each system.
2. **On the computer you want to control,** turn on **Allow control**. It is
   off until you do. The app then shows an ID and a password.
3. **On the computer in front of you,** type that ID under **Quick connect**,
   press **Connect** and give the password.

Nothing to install on the computer in front of you? Open
**[lunadesk.net/remote](https://lunadesk.net/remote)** in a browser, on a phone
or a tablet too, and type the ID there.

<p align="center">
  <img src="docs/images/app-computers.webp" alt="The app: this computer's ID on the left, your computers on the right" width="900" />
</p>

IDs work through [Lunadesk](https://lunadesk.net), which helps the two
computers find each other. The picture, the sound and the files then go
directly from one computer to the other, encrypted. On the few networks that do
not allow that, use a server of your own.

## Your own server (optional)

With a server you get a web page with all your computers, accounts for other
people, and settings for every computer in one place.

<p align="center">
  <img src="docs/images/web-computers.webp" alt="The server's web page with a list of computers" width="900" />
</p>

### 1. Set it up

Pick one computer that is usually on.

- **Windows:** run the installer and choose
  **Set up a Lunaris server of your own**.
- **Mac or Linux:** install the **full** file from the
  [download page](https://github.com/collyn/lunaris/releases/latest), open
  Lunaris → **This computer** and press **Set up a server here**.
- **Synology NAS:** add it to [Package Center](docs/synology.md).
- **Docker, or a computer without a screen:** see
  [Installing the server](docs/server.md).

### 2. Create your account

The page where you choose your name and password opens by itself. If it does
not, open **http://localhost:8090** on that computer. The page may ask for a
**setup code**, so that nobody else on your network can be first:
[where to find it](docs/server.md).

### 3. Add your computers

Press **Add computer** on the page, or **+** in the app. It gives you a link:
open it **on the computer you want to control** and follow the page. A minute
later the computer shows up in your list.

### 4. Reach it from outside

Go to **Administration → Remote access** and press **Turn on remote access**.
You get a web address of your own that works from anywhere, with nothing to
change on your router.

## What it can do

- **Screen, mouse, keyboard and sound**, with a low delay. Choose which screen
  to see, the picture quality and the frame rate.
- **Several computers at once**, each in a tab of the app.
- **One application instead of the whole screen**, in a window of its own
  (computers on your server).
- **Files and chat:** send files both ways, share the clipboard, write to the
  person at the other computer.
- **Several people on one computer**, each with their own mouse.
- **Other kinds of computers in the same list:** RustDesk, Sunshine, RDP and
  VNC.
- **Looking after computers from afar:** wake one that is off (Wake-on-LAN),
  restart it, update Lunaris on it, invite someone with a link.
- **On a phone or tablet:** touch works as a mouse, and the bar has the
  keyboard and the other controls.

## You decide who gets in

Everything about the computer you sit at is on one page, **This computer**: who
is connected now, the password, whether files and the clipboard may be used,
and whether to ask about new people. One switch turns control by ID off again.
Connections are encrypted, and accounts on your server can have two-step
sign-in.

<p align="center">
  <img src="docs/images/app-this-computer.webp" alt="The page This computer: who may connect, the server, updates" width="900" />
</p>

## Need help?

- **[The guide](https://lunadesk.net/docs)**: every feature step by step, with
  pictures. In English and Vietnamese.
- [Installing the server](docs/server.md): every way to install it, settings,
  backups, updates.
- [On a Synology NAS](docs/synology.md): Package Center or Docker.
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
