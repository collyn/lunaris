# Lunaris server: install and run

Every way to install the server, its settings, backups and updates. The short version is in the [README](../README.md#your-own-server-optional).

[← Back to the README](../README.md)


## Install the server

The server is a single file: accounts, host directory, signaling and the web
client (embedded). Download it from the
[latest release](https://github.com/collyn/lunaris/releases/latest).

**Debian / Ubuntu** (package, amd64 or arm64):

```bash
sudo apt install ./lunaris-server_<version>_amd64.deb
sudo cat /var/lib/lunaris/setup_code.txt   # one-time code for the setup page
```

The package runs the `lunaris-server` systemd service as its own `lunaris`
user (enabled and started on install, restarted on upgrade), with settings in
`/etc/lunaris/server.env` and data in `/var/lib/lunaris`. `apt remove` keeps
both; `apt purge` deletes them.

**Windows** (installer): run `lunaris-agent-installer-windows.exe` and choose
"Set up a Lunaris server of your own" (with or without the app and the agent
on the same computer; the agent then joins this server by itself), or
`lunaris-server-installer-windows.exe`, the server alone. It
registers the `LunarisServer` service and a firewall rule, keeps data in
`%ProgramData%\Lunaris\Server` (administrators only), and its last page opens
the web console to create the administrator. The setup code goes along in the
address (`http://localhost:8090/#setup-<code>`: the part after the `#` is not
sent, and the page removes it), so nobody has to copy it. Closed that page?
Run the installer again, or type the code from
`%ProgramData%\Lunaris\Server\setup_code.txt`.

**Linux and Mac, from the app** (the full package): install
`Lunaris-<version>-…-Full` (`.deb`, `.rpm`, `.pkg.tar.zst`, or the Mac's
`.zip`), open Lunaris → **This computer** → **Set up a server here** and
confirm as an administrator. The server is installed and started as below
and its page opens to create the administrator; the setup code goes along in
the address, as on Windows. Without a desktop:
`sudo /usr/lib/lunaris/lunaris-server install`. The package itself sets up
no server, and leaves one that is there alone: from then on the server has
its own updates (**Administration → Server**; on a Mac install a newer one by
hand). An update of the app installs the package without the server's
program, which a server that was set up does not need any more.

**Linux** (static binary, any distro, x86_64 or ARM64):

```bash
cd /tmp
curl -fL "https://github.com/collyn/lunaris/releases/latest/download/lunaris-server-linux-$(uname -m).tar.gz" | tar xz
sudo "./lunaris-server-linux-$(uname -m)/lunaris-server" install    # optional: --port 9000
```

`install` copies the binary to `/usr/local/bin`, creates the `lunaris-server`
systemd service (starts at boot, restarts on failure), keeps data in
`/var/lib/lunaris` and settings in `/etc/lunaris/server.env`, then prints the
web address, where the **setup code** is, and the agent token.
`lunaris-server status` / `uninstall [--purge]` manage it afterwards. Running
`install` again (a new version) only replaces the binary and the unit: the
data and settings stay.

**One way on a Linux computer with systemd: the service.** The package and
`install` both run the `lunaris-server` service with its data in
`/var/lib/lunaris`. A server that was run by hand on the computer before
(`./lunaris-server`, data in its folder or in `~/.local/share/lunaris-server`)
is taken over when the service is installed or upgraded: while the service
has no account yet, that server and its gateway are stopped and its accounts,
computers (also those added through the gateway), agent token, keys and
certificate are imported (what the service had is kept as
`*.before-import-<time>`); once the service has accounts nothing is replaced
and the command to do it is printed. On such a computer `lunaris-server`
without a command no longer starts a server by hand: it says how to install
the service, and `lunaris-server run` refuses while the service runs with the
same data folder or port. Containers (Docker) and computers without systemd
run it in the foreground, as before.

**Windows** (zip): unzip `lunaris-server-windows-x86_64.zip` and run
`lunaris-server.exe install` from an Administrator prompt (Windows service,
firewall rule, data in `%ProgramData%\Lunaris\Server`; an older server's
files in `%ProgramData%\Lunaris` are moved there, the agent's stay).

**Docker**: the published image `ghcr.io/collyn/lunaris-server` (amd64,
arm64; tags `latest`, `0.12`, `0.12.1`...), or built from the sources with
the repository's `Dockerfile` / `docker compose up -d`. On a Synology NAS:
[Synology](synology.md).

```bash
docker run -d --name lunaris-server -p 8090:8090 -p 8443:8443 -v lunaris-data:/data ghcr.io/collyn/lunaris-server:latest
docker exec lunaris-server cat /data/setup_code.txt     # one-time code for the setup page
docker exec lunaris-server cat /data/server_token.txt   # agent token
```

Publish the HTTPS port (8443) too: agents installed with the web page's
command connect to it (`wss://`, pinned to the server's certificate), also
when the page itself was opened over plain http.

Then open `http://<server>:8090`: a new server shows a **setup page** that
asks for the one-time setup code from `setup_code.txt` in its data folder
(`/var/lib/lunaris` for the Linux package and `install`,
`%ProgramData%\Lunaris\Server` on Windows, `/data` in Docker; readable by
root / Administrators only) and the name and password of the first
administrator. The code works once and setup closes for good as soon as an
account exists; the server does not write the code or the token to its log.
For unattended installs set `LUNARIS_ADMIN_PASSWORD` before the first start
instead: the `admin` account gets that password and there is no setup page.
New account passwords need at least 10 characters (existing ones keep
working). Sign-in, two-factor codes, setup and link tickets are limited per
address and per account (also against many requests at once); turning
two-factor on asks for the password again, and **Account security → Sign out
everywhere** ends every session of the account.

**Backup and restore.** The server keeps everything in its data folder: a
SQLite database (`lunaris.db`: accounts, computers, groups, install tokens,
settings) and its keys. Administrators download a backup on the web's
**Server** page (one `.tar.gz`, made while the server runs) and restore one
there (it is checked, then applied as the server restarts), or on the command
line:

```bash
sudo lunaris-server backup /root/lunaris-backup.tar.gz
sudo systemctl stop lunaris-server
sudo lunaris-server restore /root/lunaris-backup.tar.gz   # what was there is kept as *.before-import-<time>
sudo systemctl start lunaris-server
```

A backup holds the server's keys and password hashes: keep it safe. A backup
of a newer server is refused.

**Moving from the app's built-in server** (or from a server run by hand
somewhere else; on the same Linux computer `install` does it by itself, see
above). The desktop app's "server on this
computer" kept its data in `~/.local/share/lunaris-server` (Linux),
`%APPDATA%\lunaris-server` (Windows) or `~/Library/Application
Support/lunaris-server` (macOS). To take its accounts, computers, groups and
keys over into the installed service:

```bash
sudo systemctl stop lunaris-server
sudo lunaris-server import /home/<you>/.local/share/lunaris-server   # --replace if the service already has accounts
sudo systemctl start lunaris-server
```

(Windows, from an Administrator prompt: `net stop LunarisServer`,
`lunaris-server.exe import "C:\Users\<you>\AppData\Roaming\lunaris-server"`,
`net start LunarisServer`.) It copies a snapshot of the database and the
agent token, sign-in, two-factor and TLS keys, adds the computers added
through the app server's gateway to the service's, makes them readable by the
service only (the `lunaris` user of the package), and keeps a database the
service already had as `lunaris.db.before-import-<time>`. Agents keep their
token; point them at the service's address if it differs, and turn the app's
server off. Running `lunaris-server run` starts it in the foreground instead
(on a computer with systemd: only beside the service, with its own data
folder and port).

**Server gateway.** With `lunaris-agent` installed on the server's machine too
(the server package recommends it; on Windows install Lunaris Agent; Docker:
build with `--build-arg AGENT_APPIMAGE_URL=...`, see the Dockerfile), the server
runs it as its own gateway: RustDesk, Sunshine, RDP and VNC computers can then
be added and reached through the server itself, without an agent anywhere else
(a server on a VPS, a box in the LAN). The gateway listens on 127.0.0.1 only and
never shows the server's own screen. Its state and switch are on the web page's
Server tab; `LUNARIS_GATEWAY=off|on|<path of lunaris-agent>` overrides.

**Updates.** The server checks GitHub for a newer release once a day
(`LUNARIS_NO_UPDATE_CHECK` turns it off). Release files are downloaded from
lunadesk.net, or from GitHub when that fails. Administrators then see a notice on
every page of the web client and a dot on the Server tab, which says how to
update (the server never updates itself); closing the notice hides it until
the next release.

**Several people at once.** Like RustDesk, a computer takes any number of
connections at the same time, each accepted on its own (its `approve_mode`),
each with its own mouse and keyboard: nobody is pushed out when someone else
connects. Viewers of the same screen share one capture and one encoder; the
first one's size, frame rate and codec are the stream's, and its bitrate and
frame rate follow the slowest link. A viewer that cannot decode that codec
gets a stream of its own. The other computers an agent shows (RustDesk,
Sunshine, RDP, VNC) still show one viewer at a time. Both the agent and the
server need 0.7.3 or later: with an older agent the server keeps one session
per computer, as before.

## Environment variables
| Variable | Default | Description |
|---|---|---|
| `SERVER_PORT` | `8090` | HTTP port (web client, API, WebSocket signaling). This and the HTTPS port can also be changed on the web page (Server → Network → Ports, not in Docker): what is set there wins over these variables, and `lunaris-server reset-ports` forgets it |
| `LUNARIS_HTTPS_PORT` | `8443` | HTTPS port for the web client (`off` disables it). Browsers only allow game controllers, the clipboard API and WebTransport on https pages (or localhost). Agents installed with the web page's command connect here (`wss://`, certificate pinned); agents set up with a `ws://` address keep working, with a warning in `lunaris-agent status` |
| `LUNARIS_TLS_CERT`, `LUNARIS_TLS_KEY` | *(self-signed)* | PEM certificate and key for HTTPS. Without them a self-signed certificate is made once in the data directory (the browser asks to accept it) |
| `LUNARIS_DATA_DIR` | working directory | Database, agent token, keys and the first-start `setup_code.txt` (`/var/lib/lunaris` for the Linux service, `%ProgramData%\Lunaris\Server` for the Windows service, `/data` in Docker) |
| `LUNARIS_TOKEN` | *(auto-generated)* | Token for agent-to-server authentication |
| `LUNARIS_ADMIN_PASSWORD` | *(unset: setup page)* | First start only: makes the `admin` account with this password and skips the setup page (headless installs, Docker) |
| `DATABASE_URL` | `sqlite://<data dir>/lunaris.db` | SQLite database path |
| `RUST_LOG` | `info,server=debug` | Log level configuration |
| `LUNARIS_GATEWAY` | *(on when `lunaris-agent` is found)* | The server gateway: `off`, `on`, or the path of the `lunaris-agent` to run. Otherwise switched on the Server tab |
| `LUNARIS_GATEWAY_LOG` | *(agent default)* | Log level of the gateway's agent (its `RUST_LOG`) |
| `LUNARIS_TURN` | on | Built-in TURN relay (`0` disables it). Lets WebRTC connect through the server when the two sides can't reach each other directly. Credentials are made per session; it never relays to the server's own addresses (other than its relay ports) or to loopback, link-local and other special ranges. Its state and the sessions relaying now are on the web page (TURN servers → Built-in → Details) |
| `LUNARIS_TURN_PORT` | `3478` | TURN listening port (UDP) |
| `LUNARIS_TURN_RELAY_PORTS` | `49160-49260` | UDP ports used for relayed streams (open them in the firewall together with the TURN port) |
| `LUNARIS_TURN_PUBLIC_IP` | *(local addresses)* | Address to advertise when the server is behind 1:1 NAT, e.g. a cloud VM |
| `LUNARIS_WEB_DIR` | *(embedded)* | Serve the web client from this folder (with `index.html`) instead of the copy built into the server |
| `LUNARIS_CORS_ORIGINS` | *(this server only)* | Comma list of other origins (or `*`) whose pages may call the API, e.g. a web client served from another host |
| `LUNARIS_TRUSTED_PROXIES` | *(loopback)* | Comma list of IPs/CIDRs of reverse proxies whose `X-Forwarded-For` is believed (sign-in limits count the real client) |
| `LUNARIS_HSTS` | off | `1` sends Strict-Transport-Security on the HTTPS port (only with a real certificate: it removes the browser's "continue anyway" for a self-signed one) |
