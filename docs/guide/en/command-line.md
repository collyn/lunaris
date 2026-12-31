# Command line

Everything in Lunaris can be done with the app and the web page. These commands are for computers without a screen, for scripts, and for when the page cannot be reached.

There are two programs: `lunaris-agent` on every computer that can be controlled, and `lunaris-server` on the computer that runs a server. Both answer to `--help`.

## Where the programs are

| System | lunaris-agent | lunaris-server |
|---|---|---|
| Linux | `lunaris-agent` in a terminal | `lunaris-server`, with `sudo` for most commands |
| Windows, in a terminal opened as administrator | `"C:\Program Files\Lunaris Agent\lunaris-agent.exe"` | `lunaris-server.exe` in the folder the server was installed in |
| Mac | `/Applications/Lunaris.app/Contents/MacOS/lunaris-agent` | `/usr/local/bin/lunaris-server`, with `sudo` |

> **Note:** on Windows, and on a Linux computer without a desktop, Lunaris runs as a service of the system. Add `--system` to every `lunaris-agent` command there, and run it as administrator or with `sudo`. For example: `sudo lunaris-agent status --system`.

## lunaris-agent: look, join, leave

| Command | What it does |
|---|---|
| `lunaris-agent status` | Shows the server, whether it is connected, the addresses and the settings. |
| `lunaris-agent status --show-password` | The same, with the access password. |
| `lunaris-agent --join CODE` | Joins a server with the join code from **Add computer**. |
| `lunaris-agent --connect URL --user NAME` | Joins a server by signing in as an administrator. The password is read from standard input. |
| `lunaris-agent leave` | Takes this computer off its server. |
| `lunaris-agent update --check` | Says whether there is a newer version. |
| `lunaris-agent update` | Installs the newer version. Where it cannot, it says where to get it. |
| `lunaris-agent --version` | Shows the version. |

Example, a Linux server without a desktop joins:

```bash
sudo lunaris-agent --system --join LJ1.…
```

A command line can be seen by other users of the computer. `--join -` reads the code from standard input instead, and `--join @FILE` from a file.

## lunaris-agent: the ID

| Command | What it does |
|---|---|
| `lunaris-agent id status` | Shows the ID, whether it is on, and who may connect. |
| `lunaris-agent id on` / `off` | Turns control by ID on or off. |
| `lunaris-agent id password random` | Makes a new password. |
| `lunaris-agent id password -` | Reads a password you choose from standard input, at least 12 characters. |
| `lunaris-agent id guests on` / `off` | Whether anyone with the ID and the password may connect without a Lunadesk account. |
| `lunaris-agent id claim` | Prints a link. Open it signed in to Lunadesk, and that account may connect. It works once, for 10 minutes. |
| `lunaris-agent id allow CODE` | Lets an account connect, by its account code. |
| `lunaris-agent id forget ACCOUNT` | Takes an account off the list; `all` for every one. |
| `lunaris-agent id block ID` / `unblock ID` | Never lets this ID connect, or lets it again. |
| `lunaris-agent id files on` / `off` | Sending files in ID sessions. |
| `lunaris-agent id clipboard on` / `off` | The shared clipboard in ID sessions. |
| `lunaris-agent id ask-new on` / `off` | Whether the person here is asked about someone new. |
| `lunaris-agent id new-id` | Makes a new ID. The old one stops working. |

What these settings mean: [This computer: who may connect](this-computer.md).

## lunaris-agent: settings

`lunaris-agent set KEY VALUE` changes one setting. Afterwards [start the agent again](#start-the-agent-again).

| Key | Values | What it is |
|---|---|---|
| `remote-control` | `on`, `off` | Any control of this computer, by ID, through a server and directly |
| `name` | text | The computer's name on the server |
| `autostart` | `on`, `off` | Start by itself |
| `server-sessions` | `trusted`, `ask` | Whether the person here is asked about sessions through the server |
| `approve-mode` | `password`, `click`, `password-click` | How direct connections are let in |
| `clipboard` | `on`, `off` | The shared clipboard |
| `file-transfer` | `on`, `off` | Sending files |
| `file-access` | `home`, `full` | Files of the home folder only, or the whole disk |
| `direct` | `on`, `off` | Direct connections, without a server |
| `direct-port` | 1024–65535 | Their port, normally 8091 |
| `password` | `random`, `-` | The access password: a new random one, or read from standard input (12 to 128 characters) |
| `rustdesk` | `on`, `off` | Whether the RustDesk program may connect to this computer |
| `rustdesk-port` | number | Its port, normally 21128 |
| `server-update` | `allow`, `deny` | Whether administrators may update Lunaris here from the web page |
| `server-restart` | `allow`, `deny` | Whether people who may use this computer may restart it from the web page |

Example:

```bash
lunaris-agent set file-transfer off
lunaris-agent set password random
```

The rest: `lunaris-agent set --help`.

### Start the agent again

| System | Command |
|---|---|
| Linux with a desktop | `systemctl --user restart lunaris-agent` |
| Linux without a desktop | `sudo systemctl restart lunaris-agent-system` |
| Windows, PowerShell as administrator | `Restart-Service LunarisAgentService` |
| Any, in the app | **This computer → Restart sharing** |

> **Warning:** open sessions with this computer end.

## lunaris-server

| Command | What it does |
|---|---|
| `lunaris-server install` | Installs the server as a service and starts it. `--port 9000` chooses another port. |
| `lunaris-server status` | Shows whether it runs. |
| `lunaris-server backup FILE.tar.gz` | Saves everything to one file, also while the server runs. |
| `lunaris-server restore FILE.tar.gz` | Puts a backup back. Stop the server first. |
| `lunaris-server reset-ports` | Forgets the ports set on the web page. Start the server again afterwards. |
| `lunaris-server import FOLDER` | Takes over the accounts and computers of a server that was run by hand from its data folder. Stop the service first. |
| `lunaris-server uninstall` | Removes the server and keeps its data. |
| `lunaris-server uninstall --purge` | Removes the server **and all its data**. |
| `lunaris-server version` | Shows the version. |

> **Note:** installed from the `.deb` package? Remove it with `sudo apt remove lunaris-server`; `apt purge` also deletes the data.

Example, a backup and putting it back on Linux:

```bash
sudo lunaris-server backup /root/lunaris-backup.tar.gz

sudo systemctl stop lunaris-server
sudo lunaris-server restore /root/lunaris-backup.tar.gz
sudo systemctl start lunaris-server
```

### Start, stop and look at the server

| System | Stop | Start | Log |
|---|---|---|---|
| Linux | `sudo systemctl stop lunaris-server` | `sudo systemctl start lunaris-server` | `journalctl -u lunaris-server` |
| Windows, as administrator | `net stop LunarisServer` | `net start LunarisServer` | `%ProgramData%\Lunaris\Server\server.log` |
| Docker | `docker stop lunaris-server` | `docker start lunaris-server` | `docker logs lunaris-server` |
| Mac | in the app: **This computer** | in the app: **This computer** | `/Library/Logs/lunaris-server.log` |

More: [the agent](https://github.com/collyn/lunaris/blob/main/docs/agent.md) and [the server](https://github.com/collyn/lunaris/blob/main/docs/server.md) in detail.
