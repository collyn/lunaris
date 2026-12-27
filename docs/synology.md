# Lunaris Server on a Synology NAS

The server runs in Docker from the published image
`ghcr.io/collyn/lunaris-server` (amd64 and arm64), set up with Container
Manager. Nothing is compiled on the NAS.

## What it needs

- DSM 7.2 or newer with **Container Manager** (Package Center). On DSM 7.0
  and 7.1 the **Docker** package works too, from SSH (below).
- A NAS with an x86-64 processor (most "+" models) or a 64-bit ARM one
  (e.g. Realtek RTD1296, RTD1619B: the j and value series). 32-bit ARM models
  are not supported.
- These ports free on the NAS: TCP 8090 (web page, agents) and 8443 (HTTPS),
  UDP 3478 and 49160-49260 (the built-in TURN relay). DSM itself uses
  5000/5001. Other ports: change them in the compose file.

## Install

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

## Firewall

If DSM's firewall is on (**Control Panel → Security → Firewall**), allow
TCP 8090 and 8443, and UDP 3478 and 49160-49260, from the networks that
connect.

## From the internet

- **Lunadesk** (Administration → Server → Access from the internet): a public
  address without opening ports on the router.
- Or forward the ports above on the router, or put the page behind DSM's
  reverse proxy (**Control Panel → Login Portal → Advanced → Reverse
  Proxy**: HTTPS on a name of yours to `http://localhost:8090`, with the
  *WebSocket* custom headers). The proxy connects from the NAS itself, which
  the server trusts for the client's address.

## Update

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

## Without Container Manager (SSH)

```sh
sudo mkdir -p /volume1/docker/lunaris/data && cd /volume1/docker/lunaris
sudo wget -O docker-compose.yml https://raw.githubusercontent.com/collyn/lunaris/main/scripts/packaging/docker/synology/docker-compose.yml
sudo docker compose up -d        # Docker package on DSM 7.0/7.1: sudo docker-compose up -d
sudo cat data/setup_code.txt
```

## Notes

- The server gateway (reaching RustDesk, Sunshine, RDP and VNC computers
  through the server) needs the agent beside the server, which this image
  does not carry. Add those computers through an agent on a computer of the
  same network instead.
- Backups: the `docker/lunaris/data` folder is all there is to keep (Hyper
  Backup, snapshots).
