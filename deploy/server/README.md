# Run an apivo server for your team

The server keeps your team's shared workspaces. It is one program with its data in one folder. Everyone signs in with their own account, edits the same collections, and keeps working when the server is out of reach.

You need a Linux machine (64-bit Intel, AMD or ARM) with Docker Engine 25 or later and Docker Compose 2.24 or later, and a port your teammates can reach. `docker version` and `docker compose version` show what you have.

## Set it up

Get `compose.yaml` from the newest release:

```sh
mkdir apivo-server && cd apivo-server
curl -fsSLO "$(curl -fsSL 'https://api.github.com/repos/ntbang0901/apivo/releases?per_page=1' | grep -o 'https://[^"]*/compose\.yaml')"
```

Answer three questions, then start it:

```sh
docker compose run --rm server setup
docker compose up -d
```

`setup` asks for the address your teammates will use (a public IP such as `203.0.113.5` is enough; without a port it gets 8443), your username, and a password of at least 12 characters. It ends with an **invite link** like this:

```
apivo://server?at=https://203.0.113.5:8443&cert=sha256:…
```

The server makes its own certificate. The link carries its fingerprint, so apivo recognizes your server and nothing else at that address.

Nothing listens before `setup` has created your account, so nobody else can claim the server. If you ran `docker compose up -d` first, the server waits and starts listening within a quarter of a minute after `setup`.

`docker compose ps` shows `healthy` about half a minute after the start.

## Open the port

Teammates connect to port **8443** (TCP). Open it in the firewall of your hosting provider. A port published by Docker is not covered by `ufw` rules on the same machine.

To use another port, change the first number under `ports` in `compose.yaml` and give `setup` that port in the address.

## Connect the app

1. In apivo, choose **File > Sync with a server…** and paste the invite link.
2. Sign in with the username and password you chose.
3. Choose **Create on server** to upload the open workspace, and keep **Who can open it** on **Team can edit**.

The workspace now stays in step on every machine connected to it.

## Add your teammates

```sh
docker compose exec server apivo-server member add linh --name "Linh Tran"
```

It prints a short message to send them privately: the invite link, their username and a one-time code. They paste the link into apivo, type the code as the password, and choose their own password. The code works once, for 7 days. Then they choose **Download** to get a shared workspace.

```sh
docker compose exec server apivo-server member list
docker compose exec server apivo-server member role linh admin
docker compose exec server apivo-server member off linh    # signs out every device at once
docker compose exec server apivo-server member on linh
```

| Role | What it can do |
| --- | --- |
| `developer` (default) | Open and edit the workspaces shared with the team, create workspaces |
| `admin` | The same, plus manage team rules and read the audit log |
| `team-manager` | Open and manage every workspace, including private ones |

The person who ran `setup` owns the server and can do everything. None of these roles can change the server's settings.

Who can open a workspace is chosen per workspace in the app, under **Sync**: the whole team with editing, the whole team read-only, or private.

## Everyday care

```sh
docker compose logs -f                                     # what the server is doing
docker compose exec server apivo-server invite             # the address and invite link again
docker compose exec server apivo-server reset-password an  # a forgotten password
```

Add `--also-2fa` to `reset-password` when the phone and the recovery codes are both gone.

The server starts again by itself after a reboot.

### Change the address or another setting

`server.yaml` in the data volume holds the settings, such as `address` or how long history is kept. Edit it, restart, and send your teammates the new invite link if the address changed:

```sh
docker run --rm -it -v apivo_data:/data alpine vi /data/server.yaml
docker compose restart
docker compose exec server apivo-server invite
```

Leave `listen` as it is: it is the address inside the container.

### Send reset mails

Without this, a forgotten password needs you and `reset-password`. With a mail server, people send themselves a link.

Keep the password of the mail account in the data volume. Type it, press Enter, then Ctrl-D:

```sh
docker run --rm -i -v apivo_data:/data alpine sh -c 'umask 077 && cat > /data/smtp-password && chown 65532:65532 /data/smtp-password'
```

Add this to `server.yaml`, the way shown above:

```yaml
mail:
  host: smtp.example.com
  port: 587
  security: starttls      # or tls, usually on port 465
  user: apivo@example.com
  passwordFile: /data/smtp-password
  from: "apivo <no-reply@example.com>"
```

The image holds no list of certificate authorities, so lend it the one of your machine. Add a line under `volumes` of the server in `compose.yaml`:

```yaml
    volumes:
      - data:/data
      - /etc/ssl/certs/ca-certificates.crt:/etc/ssl/certs/ca-certificates.crt:ro
```

On Fedora and RHEL the file on your machine is `/etc/pki/tls/certs/ca-bundle.crt`: put that before the first colon. A mail server with a certificate from your own authority needs that authority named too: `ca: /data/mail-ca.pem` under `mail`.

Run `docker compose up -d`. Each person then adds their address in the app: on the server's tab, under **My account**. When a mail does not arrive, `docker compose logs` says why.

### Upgrade

Download the `compose.yaml` of the new release over the old one (the same command as above), then:

```sh
docker compose up -d
```

Your data stays in the `apivo_data` volume. If you changed `compose.yaml`, make the same change in the new one.

### Back up and restore

Stop the server first. A copy taken while it runs can miss the latest changes.

```sh
docker compose stop
docker run --rm -v apivo_data:/data:ro -v "$PWD":/backup alpine sh -c 'umask 077 && tar -czf /backup/apivo-data.tar.gz -C /data .'
docker compose start
```

The backup holds the server's keys and certificate. Keep it as private as the server itself.

To restore, on this machine or a new one with the same `compose.yaml`:

```sh
docker compose down
docker compose create
docker run --rm -v apivo_data:/data -v "$PWD":/backup alpine sh -c 'find /data -mindepth 1 -delete && tar -xzf /backup/apivo-data.tar.gz -C /data'
docker compose up -d
```

### Remove

```sh
docker compose down        # stops the server and keeps its data
docker compose down -v     # also deletes the data, for good
```

## With a domain name

If a domain points at the machine, Caddy can get a certificate that browsers trust. Put [`compose.caddy.yaml`](compose.caddy.yaml) (also part of each release) next to `compose.yaml`, and write a file named `.env` beside them:

```
COMPOSE_FILE=compose.yaml:compose.caddy.yaml
APIVO_DOMAIN=apivo.example.com
```

Open ports 80 and 443, then:

```sh
docker compose run --rm server setup --tls proxy --trusted-proxy 10.231.84.2
docker compose up -d
```

Give `setup` the address `https://apivo.example.com`. `10.231.84.2` is the address Caddy has on the network between the two. The server has no port of its own there and answers nobody but Caddy. Every other command in this guide stays the same.

A server that already runs without a domain moves over by editing its `server.yaml` as shown above: set `address`, and add `tls: proxy` and `trustedProxies: ["10.231.84.2"]`. Then write `.env` and run `docker compose up -d`.

## Without Docker

Each release also has the program by itself, `apivo-server-linux-amd64` and `apivo-server-linux-arm64`. It needs no library on the machine. Check it against `SHA256SUMS.txt`, then:

```sh
sudo install -m 755 apivo-server-linux-amd64 /usr/local/bin/apivo-server
sudo useradd --system --home-dir /var/lib/apivo --shell /usr/sbin/nologin apivo
sudo install -d -o apivo -g apivo -m 700 /var/lib/apivo
sudo -u apivo apivo-server setup
```

Save this as `/etc/systemd/system/apivo.service`:

```ini
[Unit]
Description=apivo server
After=network-online.target
Wants=network-online.target

[Service]
User=apivo
ExecStart=/usr/local/bin/apivo-server serve
Restart=on-failure
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/var/lib/apivo

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl enable --now apivo
```

Run the other commands as the same user, for example `sudo -u apivo apivo-server member add linh`. Logs are in `journalctl -u apivo`.

`server.yaml` in the data folder holds the settings, such as `listen`, `address`, your own certificate (`tls: files`) or how long history is kept. Restart the server after editing it.
