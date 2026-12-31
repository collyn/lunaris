# Set up a server

A Lunaris server keeps the list of your computers and the accounts of the people who may use them. It has a web page, so you can also use your computers from a browser.

## Do you need one?

You do **not** need a server to reach one computer from another: use its ID, see [Connect by ID](connect-by-id.md).

A server is worth it when you want to:

- see all your computers in one list, in the app and in a browser;
- give other people their own account, and decide which computers each of them may use;
- change the settings of your computers, update and restart them from one place;
- have RustDesk, Sunshine, RDP or VNC computers in the same list.

Choose a computer that stays on: a desktop computer at home, an office server, a NAS or a rented server. When it is off, nobody can use the server. If somebody has already set up a server for you, do not make a second one: [sign in to that one](sign-in.md).

## On Windows

1. Download the Windows file from the [download page](https://github.com/collyn/lunaris/releases/latest) and run it.
2. At **What is Lunaris for on this computer?** choose **Set up a Lunaris server of your own**. Leave **Also control and be controlled on this computer** on if you also use Lunaris on this computer.
3. On the last page leave **Create the administrator account now** on, and finish.
4. Your browser opens the server's page. Continue with [Create the first account](#create-the-first-account).

The server starts with Windows, also before anyone signs in. Lunaris is on this computer already? Run the installer again and choose the same.

## On a Mac or Linux computer, from the app

1. From the [download page](https://github.com/collyn/lunaris/releases/latest) take the file with **Full** in its name: it brings the server along. There is one for Mac, Ubuntu and Debian, Fedora, and Arch.
2. Install it and open Lunaris → **This computer**.
3. Under **Server on this computer** press **Set up a server here**, and confirm as an administrator of the computer.

   ![The card Server on this computer with the button Set up a server here](../images/server-setup-app-set-up-en.webp)

4. After a moment the server's page opens in your browser. If you closed it, press **Create the administrator account**.

   ![The server runs and has no administrator yet](../images/server-setup-app-create-account-en.webp)

> **Note:** if the button says **Get the server** instead, you installed the file without a server. Take the **Full** one.

## Create the first account

The first page of a new server makes the first administrator. This can be done only once.

![The first page of a new server](../images/server-setup-first-page-en.webp)

1. **Setup code:** proves that the server is yours, so that nobody else on your network can be first. If the installer or the app opened the page, the code is filled in for you and this box is not shown.
2. **Username:** `admin`, or any name you like.
3. **Password:** at least 10 characters. Type it again under **Confirm password**.
4. Press **Create administrator**. You are signed in.

The page then asks whether you want to use the server from outside your home or office. You can do it now or later: see [Reach it from outside](remote-access.md). Next, [add your computers](add-computers.md).

### Where the setup code is

It is in a file on the server that only administrators can read:

| Server installed | File |
|---|---|
| On Windows | `%ProgramData%\Lunaris\Server\setup_code.txt` |
| On Linux | `/var/lib/lunaris/setup_code.txt` |
| On a Mac | `/Library/Application Support/Lunaris Server/setup_code.txt` |
| In Docker | `/data/setup_code.txt` inside the container |
| Synology, Package Center | `setup_code.txt` in the shared folder **lunaris** |
| Synology, Docker | `docker/lunaris/data/setup_code.txt` |

On Linux: `sudo cat /var/lib/lunaris/setup_code.txt`.

## On a Synology NAS

You need DSM 7 on a 64-bit NAS.

### With Package Center

1. In **Package Center → Settings → General**, set *Trust Level* to **Any publisher**.
2. In **Package Center → Settings → Package Sources**, press **Add**: name `Lunaris`, location `https://lunadesk.net/synology/index.json`.
3. In **Package Center → Community**, choose **Lunaris Server** and press **Install**.
4. The wizard asks for a password for the first administrator, `admin`. If you leave it empty, the server's page asks for the setup code instead.
5. Open **Lunaris** in the main menu of DSM and sign in.

### With Docker (Container Manager)

1. In **File Station**, make the folder `lunaris` inside `docker`, and in it a folder `data`.
2. In **Container Manager → Project → Create**, choose the path `/docker/lunaris` and paste [this docker-compose.yml](https://github.com/collyn/lunaris/blob/main/scripts/packaging/docker/synology/docker-compose.yml).
3. Finish the wizard, then open `http://<address of the NAS>:8090`.

More about both ways, and about DSM's firewall: [Lunaris Server on a Synology NAS](https://github.com/collyn/lunaris/blob/main/docs/synology.md).

## Move or back up a server

Everything the server knows can be saved to one file.

1. On the old server: **Administration → Server → Storage & backup → Download backup**.
2. Set up the new server as above and make any administrator account.
3. On the new server: **Storage & backup → Choose a backup…**, take the file, and press **Restore**.
4. Sign in with an account of the old server.

> **Warning:** the file holds the server's keys and the scrambled passwords. Keep it somewhere safe.

If the new server has another address, your computers have to be told: on each of them open **This computer → Use another server**. See also [Backup and restore](server-settings.md#backup-and-restore).

## If it does not work

- **The page does not open.** On the server itself open `http://localhost:8090`. Works there but not from another computer? Use the server's network address, for example `http://192.168.1.5:8090`, and let ports 8090 and 8443 through its firewall.
- **"Wrong setup code".** Read the file again: a code works only for the server it was made for.
- **The page asks you to sign in instead.** The server already has an account.
- **The browser warns about the certificate** at `https://…:8443`. The server made that certificate itself. Choose **Advanced**, then continue.

## Without a screen: Linux package, single file, Docker

**Ubuntu and Debian:**

```bash
sudo apt install ./lunaris-server_<version>_amd64.deb
sudo cat /var/lib/lunaris/setup_code.txt
```

**Any Linux with systemd:**

```bash
cd /tmp
curl -fL "https://github.com/collyn/lunaris/releases/latest/download/lunaris-server-linux-$(uname -m).tar.gz" | tar xz
sudo "./lunaris-server-linux-$(uname -m)/lunaris-server" install
```

**Docker:**

```bash
docker run -d --name lunaris-server -p 8090:8090 -p 8443:8443 -v lunaris-data:/data ghcr.io/collyn/lunaris-server:latest
docker exec lunaris-server cat /data/setup_code.txt
```

| Port | Used for |
|---|---|
| TCP 8090 | the web page |
| TCP 8443 | the web page with HTTPS, and the computers you add |
| UDP 3478 and 49160–49260 | passing the picture on when two computers cannot reach each other |

Every other detail: [Lunaris server: install and run](https://github.com/collyn/lunaris/blob/main/docs/server.md).
