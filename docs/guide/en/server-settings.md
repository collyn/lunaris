# Server settings and updates

Keep your server up to date, save a backup, and change its ports. All of this is under **Administration → Server** on the server's web page, for administrators only.

## Update the server

When a new version is out, administrators see a notice on the web page, and a dot at **Administration**.

![The notice about a new version](../images/server-settings-notice-en.webp)

1. Press **Update now** in the notice, or open **Administration → Server → Version & updates**.

   ![The part Version and updates](../images/server-settings-version-en.webp)

2. Press **Update now** and confirm. The server restarts: whoever is connected is cut off for a moment, and the computers come back by themselves.
3. When it says **Updated to Lunaris** and the version, press **Reload the page** if that button is shown.

Then update your computers too: [Look after computers from afar](manage-computers.md).

The server looks for a new version once a day; **Check for updates** looks now. It never updates without you. The **✕** of the notice hides it until the next version.

### When there is no Update now

Not every server can update itself. The page then shows **How to update** with the steps for yours.

| Server installed | How to update |
|---|---|
| Windows; Linux package for Ubuntu and Debian; Linux from the app or with `install` | **Update now** on the page |
| Docker | `docker compose pull`, then `docker compose up -d` |
| Synology, Package Center | **Update** in Package Center |
| Mac | Install the newer version by hand |

## Backup and restore

Open **Storage & backup**.

![The part Storage and backup](../images/server-settings-backup-en.webp)

**Download backup** saves one file with everything: accounts, computers, groups, settings and keys. The server keeps running. Do this now and then, and before you move the server.

To bring a backup back:

1. Press **Choose a backup…** and take the file.
2. Press **Restore**. Accounts, computers and keys become those of the backup, and everyone is signed out.
3. On Linux and in Docker the server restarts by itself. If the page asks you to restart it, [turn it off and on again](#turn-the-server-off-and-on).
4. Sign in with an account of the backup.

What was there before is kept in the data folder. A backup of a newer server is refused: update this one first.

> **Warning:** the file holds the server's keys and the scrambled passwords. Keep it somewhere safe.

## Turn the server off and on

In the app, on the computer the server runs on: **This computer → Server on this computer**.

![The switch of the server in the app](../images/server-setup-app-running-en.webp)

Off means off: nobody can sign in, everyone connected through it is cut off, and it stays off after a restart of the computer. Accounts, computers and settings are kept. **Open web page** opens the server's page.

On a Synology NAS use Package Center instead, and without a screen the [command line](command-line.md#start-stop-and-look-at-the-server).

## Change the ports

Open **Network**. The server has two addresses: one without HTTPS (port 8090) and one with it (port 8443).

![The part Network](../images/server-settings-network-en.webp)

1. Type the new ports and press **Save**.
2. Confirm. If you had opened the page on the old port, it moves to the new one and you sign in again.

> **Warning:** computers and apps that know the old port lose the server until they get the new address. Change the ports before you add computers, or leave them.

**HTTPS port → On** should stay on. Without it, browsers do not allow gamepads and the clipboard on the page, and computers connect unprotected.

In Docker the ports are set where the container is started. Locked out after a change? Use [`lunaris-server reset-ports`](command-line.md#lunaris-server).

## HTTPS and certificates

A new server makes its own certificate. The connection is encrypted, but browsers do not know the certificate and warn once: choose **Advanced**, then continue.

To get rid of the warning:

- the easy way: [turn on remote access](remote-access.md). The address you get has a certificate browsers know;
- with a domain of your own: give the server your certificate, with the settings `LUNARIS_TLS_CERT` and `LUNARIS_TLS_KEY`, and restart it.

## Server gateway

The gateway lets the server itself reach RustDesk, Sunshine, RDP and VNC computers, so you need no other computer with Lunaris for them. It never shows the server's own screen.

![The part Server gateway](../images/server-settings-gateway-en.webp)

- **State** says **Running** when it can be used. If it says that `lunaris-agent` is not installed on this server, install Lunaris there too.
- **Turn off** and **Turn on** switch it.

How to add those computers: [RustDesk, Sunshine, RDP and VNC](other-computers.md).

## About

Links to the website, the releases, and the place to report a problem.

## Settings in a file

Some settings are not on the page: your own certificate, the relay's ports, turning the check for updates off. They are written in a file, and work after a restart of the server.

| Server | File |
|---|---|
| Linux | `/etc/lunaris/server.env` |
| Windows | `%ProgramData%\Lunaris\Server\server.env` |
| Mac | `/usr/local/etc/lunaris/server.env` |
| Docker | the environment of the container |

The whole list: [environment variables of the server](https://github.com/collyn/lunaris/blob/main/docs/server.md#environment-variables).
