# Lunaris Server on a Synology NAS

Two ways, both for DSM 7 on a 64-bit NAS (x86-64, the "+" models, or 64-bit
ARM such as the Realtek RTD1296 and RTD1619B of the j and value series;
32-bit ARM models are not supported):

- **Package Center** (recommended): the *Lunaris Server* package, with its
  icon in DSM's main menu, started and stopped by DSM, updated from Package
  Center.
- **Docker** (Container Manager): the published image
  `ghcr.io/collyn/lunaris-server`.

Either needs these ports free on the NAS: TCP 8090 (web page, agents) and
8443 (HTTPS), UDP 3478 and 49160-49260 (the built-in TURN relay). DSM itself
uses 5000/5001.

## Package Center

### Install

1. **Package Center → Settings → General**: *Trust Level*, allow
   **Any publisher** (the package is not signed by Synology; DSM asks once
   per install or update to agree to a third-party package).
2. **Package Center → Settings → Package Sources → Add**: name `Lunaris`,
   location `https://collyn.github.io/lunaris/index.json`.
3. **Package Center → Community**: *Lunaris Server* → **Install**.
   - The wizard asks the password of the first administrator, `admin` (at
     least 10 characters). Left empty, the page asks for a one-time code
     instead, in **File Station → lunaris/setup_code.txt**.
   - The data (accounts, computers, keys, the database) goes in the shared
     folder **lunaris**, made on the volume of the package.

Without the package source: download `lunaris-server-<version>-synology.spk`
from the [releases](https://github.com/collyn/lunaris/releases) and use
**Package Center → Manual Install**.

### Use

The **Lunaris** icon in DSM's main menu opens the server's page
(`http://<NAS address>:8090`) in a new tab. Package Center starts, stops and
shows the log of the server (*Lunaris Server → Action → View Log*).

### Update

Package Center checks the package source about once a day and shows
**Update** on *Lunaris Server* when there is a new release (or install the
new `.spk` with Manual Install). The `lunaris` shared folder stays.

### Uninstall

The data stays in the `lunaris` shared folder: installing again carries on
from it. To remove it too, delete that folder (**Control Panel → Shared
Folder**).

### Firewall

If DSM's firewall is on (**Control Panel → Security → Firewall**), the rules
can pick the application *Lunaris Server* (web page and agents, TURN relay)
instead of port numbers.

## Docker (Container Manager)

### Install

1. **File Station**: in the `docker` shared folder (Container Manager makes
   it), create the folder `lunaris`, and in it `data`.
2. **Container Manager → Project → Create**:
   - Project name: `lunaris`
   - Path: `/docker/lunaris`
   - Source: *Create docker-compose.yml*, and paste
     [`scripts/packaging/docker/synology/docker-compose.yml`](../scripts/packaging/docker/synology/docker-compose.yml)
     (or upload it).
   - Next, Next, **Done**: the image is pulled and the server starts.
3. Open `http://<NAS address>:8090`. The page asks for a one-time code to
   make the first administrator: it is in **File Station →
   docker/lunaris/data/setup_code.txt** (download it or open it with Text
   Editor). The file is removed once the administrator is made.
4. Add computers from the page (**Add computer**). The agent token, if you
   install agents by hand, is in `docker/lunaris/data/server_token.txt`.

The container uses the NAS's network (`network_mode: host`): the TURN relay
finds the NAS's address by itself, and Wake-on-LAN packets reach the LAN.

### Firewall

If DSM's firewall is on (**Control Panel → Security → Firewall**), allow
TCP 8090 and 8443, and UDP 3478 and 49160-49260, from the networks that
connect.

### Update

- **Container Manager → Image**: when `ghcr.io/collyn/lunaris-server` shows
  *Update available*, choose **Update**; the project restarts with the new
  image.
- Or over SSH, in the project's folder (always works):
  ```sh
  cd /volume1/docker/lunaris && sudo docker compose pull && sudo docker compose up -d
  ```

The data in `docker/lunaris/data` stays. The page's own *Update now* is not
offered in Docker.

To stay on one release line, write it instead of `latest` (e.g.
`ghcr.io/collyn/lunaris-server:0.12`, the newest 0.12.x).

### Without Container Manager (SSH)

```sh
sudo mkdir -p /volume1/docker/lunaris/data && cd /volume1/docker/lunaris
sudo wget -O docker-compose.yml https://raw.githubusercontent.com/collyn/lunaris/main/scripts/packaging/docker/synology/docker-compose.yml
sudo docker compose up -d        # Docker package on DSM 7.0/7.1: sudo docker-compose up -d
sudo cat data/setup_code.txt
```

## From the internet

- **Lunadesk** (Administration → Server → Access from the internet): a public
  address without opening ports on the router.
- Or forward the ports above on the router, or put the page behind DSM's
  reverse proxy (**Control Panel → Login Portal → Advanced → Reverse
  Proxy**: HTTPS on a name of yours to `http://localhost:8090`, with the
  *WebSocket* custom headers). The proxy connects from the NAS itself, which
  the server trusts for the client's address.

## Notes

- The package and the Docker image carry the server only. The server
  gateway (reaching RustDesk, Sunshine, RDP and VNC computers through the
  server) needs the agent beside the server: add those computers through an
  agent on a computer of the same network instead.
- Backups: the data folder is all there is to keep (Hyper Backup,
  snapshots): the `lunaris` shared folder for the package,
  `docker/lunaris/data` for Docker.
