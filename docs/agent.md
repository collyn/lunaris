# Lunaris agent and stream window

Installing the agent on the computers to control, its command line, the stream window, and direct connections without a server.

[← Back to the README](../README.md)


## Install the agent (the computers to control)

The **agent** (`lunaris-agent`) shares a computer with a Lunaris server. It
has no window: it is a command-line program that runs as a service, and
everything else is done on the server's web page (Computers): adding the
computer, its settings (when the computer allows it, see below), its access
password. The easiest way is the one-line installer the web page shows under
**Computers → Add** (it carries a one-time install token); the manual steps
are below. The command fetches the script pinned to the server's certificate
(`curl --pinnedpubkey`, or a certificate check in PowerShell), and the script
installs only release files whose SHA-256 matches the release's signed
`SHA256SUMS` (written into the script by the server, or checked against the
signature with OpenSSL 3).

**Linux desktop** (shares the screen of a desktop user):

```bash
# what the web page's command does (Ubuntu 24.04+, Debian 13+; other distros get the AppImage):
curl -fsSL https://<server>/install/agent.sh | sudo LUNARIS_INSTALL_TOKEN='lit_…' bash -s -- [--name NAME]

# by hand, from the release files:
sudo apt install ./lunaris-agent_<ver>_amd64.deb
LUNARIS_INSTALL_TOKEN='lit_…' lunaris-agent --enroll --server https://<server>   # as the desktop user, not root
```

An agent that is installed already (the package from the releases page)
needs no command: its tray icon's **This computer…** opens the Lunaris
app at **This computer** (without the app, a small window of its own), where
the computer is connected to a server by signing in (the
server's address, an administrator's name and password) or by pasting the
**join code** that **Add computer** shows. The same page leaves the
server (the server removes the computer), turns the agent's start with the
computer on or off, and shows a newer release with an **Update now** button
(the .deb package and the Windows installer; the release is checked against
its signature first). The same from a terminal: `lunaris-agent --join CODE`,
`lunaris-agent --connect URL --user NAME`, `lunaris-agent leave`,
`lunaris-agent set autostart on|off`, `lunaris-agent update`.

`--enroll` saves the server and the token in
`~/.config/lunaris-agent/agent_config.json` and enables the systemd **user**
service `lunaris-agent.service` for that user only (it starts with the
graphical session of GNOME, KDE Plasma and other systemd sessions; desktops
without one use the login entry `~/.config/autostart/lunaris-agent.desktop`
it also writes, and computers without systemd only that). The package also
enables `lunaris-capture.service` (root; unattended screen capture on
Wayland without the portal prompt, see `docs/linux-capture-service.md`) and
the uinput udev rule for remote keyboard and mouse. Manage it in the session
with `systemctl --user status|restart|stop lunaris-agent` and
`journalctl --user -u lunaris-agent`.

**Linux headless** (a VPS or a server without a desktop: it reaches computers
of other types — RDP, VNC, Sunshine — added through it, and offers direct
access; it shares no screen):

```bash
curl -fsSL https://<server>/install/agent.sh | sudo LUNARIS_INSTALL_TOKEN='lit_…' bash -s -- --headless
# or by hand:
sudo apt install --no-install-recommends ./lunaris-agent_<ver>_amd64.deb
sudo LUNARIS_INSTALL_TOKEN='lit_…' lunaris-agent --system --enroll --server https://<server>
```

The installer picks this mode by itself when the user has no graphical
session and no login screen starts at boot. `--system` uses the system
service `lunaris-agent-system.service`: user `lunaris-agent`, data in
`/var/lib/lunaris-agent`, hardened like the server's unit; `--enroll` enables
and starts it. The `lunaris-agent` package has no Qt or desktop dependency
(portal, PipeWire and VA-API drivers are only recommended).

**Windows**: run the server's one-line PowerShell installer (Computers → Add)
in an elevated PowerShell, or `lunaris-agent-installer-windows.exe`. It
installs the agent as the `LunarisAgentService` Windows service (as SYSTEM in
the console session, so it can control the logon screen and elevated
windows; starts at boot) and, as an optional component that is selected by
default, the approval helper.

The installer first asks what Lunaris is for on this computer; run it again to
change that. Silently (`/S`), `/PURPOSE=` says it:

| `/PURPOSE=` | Installed |
|---|---|
| `both` | the app, the agent, the tray icon |
| `control` | the app only: nothing runs in the background |
| `share` | the agent and the tray icon |
| `server` | a server of your own, and `both` |
| `server-only` | the server alone |

`/UPDATE` keeps the parts there are (agents update themselves with it). `/S`
alone installs `both` and leaves a server as it is. No choice removes a server
already there: it has its own entry in Windows' list of apps, and its data
stays after that.

Join a server from an elevated prompt:

```powershell
$env:LUNARIS_INSTALL_TOKEN='lit_…'; & "C:\Program Files\Lunaris Agent\lunaris-agent.exe" --system --enroll --server https://<server>
Restart-Service LunarisAgentService
```

Settings and the log are in `%ProgramData%\Lunaris` (administrators only).
An earlier version's agent window settings (`%APPDATA%\lunaris-agent`) are
taken over by the installer when the service has none yet.

**On the command line** (every platform; add `--system` for the system
service's config, as root / administrator):

```bash
lunaris-agent status [--show-password]   # server, running/connected, addresses, settings
lunaris-agent set direct on              # see `lunaris-agent set --help` for the keys
lunaris-agent set password random        # or `-` to read one from stdin (12 to 128 characters)
lunaris-agent set file-access full       # whole disk for file transfer
lunaris-agent set legacy-direct off      # refuse apps from before TLS (password in a plain ws:// URL)
lunaris-agent --import-config FILE       # merge another agent_config.json
lunaris-agent --probe-encoders           # which hardware encoders work
```

A change made with `set` applies when the agent starts again
(`systemctl --user restart lunaris-agent`, `sudo systemctl restart
lunaris-agent-system`, `Restart-Service LunarisAgentService`). A computer
added to a server is managed from it: the server's administrators change the
same settings, and see the access password, on the web page (Computer
settings), where they apply at once. File transfer reaches the home folder by
default, also for the Windows service (the logged-on user's profile, not the
whole disk).

**Approval helper** (`lunaris-approval-helper`, in the agent's package; the
only part that needs Qt, which a headless install leaves out): a tray
program for the person at the computer. When someone connects without the
access password (approval modes `click` and `password-click`), it asks
"accept this connection?". Without it only the password lets anyone in. It
talks to the agent over a local channel only (a named pipe of the service
on Windows, which only trusts a helper from the agent's own folder; a socket
in `$XDG_RUNTIME_DIR` of the user's agent on Linux), and starts at every
login (`/etc/xdg/autostart`, the HKLM Run key on Windows). The headless
system service has no one to ask.

## Install the stream window (the computers that control)

Any browser works as a viewer. The **Lunaris viewer** (`lunaris-client`) is
a small native stream window with hardware video decoding and the lowest
latency (games): on the server's web page, **Open in the Lunaris app** on a
computer opens it. Started by itself it shows its home: computers by ID, the
computers of your server (those reached through VNC, RustDesk, RDP or
Sunshine too), this computer, and settings. Each computer opens in a window
of its own, so several can be open at once.

From 0.11 the viewer comes in the same download as the agent and its tray
(the separate "Lunaris Client" packages of earlier versions are replaced by
it when it is installed). On a computer that only views others nothing of
the agent runs: it starts once the computer is added to a server. The Windows
installer asks what Lunaris is for on this computer (above); on macOS there is one app, `Lunaris.app`:
a click opens its window, and the agent and the menu bar icon run from inside
it once sharing is turned on (macOS then asks for Screen & System Audio
Recording and Accessibility: the page "This computer" leads there). The AppImage runs the viewer when
started without arguments or with a `lunaris://` link, and the agent with
the agent's arguments or under the agent's name (`--agent` / `--client`
choose).

| System | Package |
|---|---|
| Ubuntu 24.04+, Debian 13+ | `sudo apt install ./lunaris-agent_<ver>_amd64.deb` |
| Fedora | `sudo dnf install ./lunaris-agent-<ver>-1.fc<NN>.x86_64.rpm` |
| Arch Linux | `sudo pacman -U lunaris-agent-<ver>-1-x86_64.pkg.tar.zst` |
| Other Linux (glibc 2.35+) | `lunaris-agent-linux-x86_64.AppImage` (save it as `Lunaris.AppImage`) |
| Windows | `lunaris-agent-installer-windows.exe` |
| macOS | `Lunaris-<ver>-macos-<arm64/x86_64>.zip` |

The release page also has each of these under a plainer name
(`Lunaris-<ver>-Ubuntu-Debian.deb`, `Lunaris-<ver>-Mac-AppleSilicon.zip`, …;
`scripts/packaging/easy-names.sh`), and `…-Full` packages that bring a server
along to set up from the app ([server.md](server.md#install-the-server)).
Updates use the names above.

The distro packages use the system's Qt and PipeWire and carry their own small
static FFmpeg (hardware encoders/decoders, x264, SVT-AV1), so they work the same
on every distro. Qt is recommended, not required: a server installs the agent
without it (`apt --no-install-recommends`, `dnf --setopt=install_weak_deps=False`).

## Connect directly, without a server

On a LAN, a VPN or through a forwarded port, a computer can also be reached
without installing it against a server. On the computer to control, run
`lunaris-agent set direct on` (then restart the agent) or
`lunaris-agent --cli --direct`: it prints the computer's addresses (port
8091, `--direct-port` / `set direct-port` change it) and its access password
(`lunaris-agent status --show-password` shows it later). On the server's web
page, **Computers → Add computer** with that address and password adds it: the
server connects out to it.

The direct listener speaks TLS with a certificate the agent keeps next to its
config (`direct_tls_cert.der`); the password is checked with SPAKE2 (bound to
that certificate), so whoever answers at the address can't test passwords
offline. A server pins the certificate of a computer it added by address the
first time an agent that keeps it answers: if the computer is reinstalled,
**reset key** on its card accepts the new one. Agents from before 0.7.1 still
connect (older password check, certificate not pinned) until they are updated.

**RustDesk clients** (`lunaris-agent set rustdesk on`, port 21128 by default;
RustDesk itself uses 21118): an unmodified RustDesk connects by address with
the access password — type `address:21128`. RustDesk's direct IP access is
**unencrypted** (only the password is protected): keep it to a LAN or a VPN.

## Linux host (X11 and Wayland)
Remote input uses virtual devices on `/dev/uinput` (like Sunshine), which works on X11 and every Wayland compositor. Grant access once:

```bash
sudo scripts/linux-host/setup-host.sh                         # udev rule + load uinput
sudo scripts/linux-host/setup-host.sh --kms target/release/lunaris-agent  # optional: KMS capture
sudo scripts/linux-host/setup-host.sh --uninstall
```

On Wayland the screen is captured through the XDG desktop portal + PipeWire. The first session asks which monitor to share; the choice is remembered (`~/.config/lunaris/screencast-token`). Frames stay on the GPU end to end (DMA-BUF → VAAPI) when encoding with VAAPI on the GPU that drives the displays.

| Variable | Default | Description |
|---|---|---|
| `LUNARIS_RENDER_NODE` | *(auto: display GPU)* | Render node for VAAPI/EGL, e.g. `/dev/dri/renderD129` |
| `LUNARIS_PIPEWIRE_ZERO_COPY` | `1` | `0` reads frames back to the CPU in the capture thread |
| `LUNARIS_CAPTURE` | *(auto)* | `kms` uses KMS capture on Wayland (needs `--kms` setup above) |
| `LUNARIS_EMBED_HOST_CURSOR` | `0` | `1` draws the cursor into the video instead of the client overlay |
