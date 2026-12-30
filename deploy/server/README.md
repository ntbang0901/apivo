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
docker compose exec server apivo-server status             # how it is doing: people, disk, last backup
docker compose exec server apivo-server doctor             # what needs attention, and how to fix it
docker compose exec server apivo-server audit --since 7d   # who did what
docker compose exec server apivo-server invite             # the address and invite link again
docker compose exec server apivo-server reset-password an  # a forgotten password
```

You do not have to use the command line for this. In the app, the server's tab has an **Operations** section for the owner: the same checks, the backups, and how long history, the audit log and sign-ins are kept.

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

When a release stores data differently, the server first keeps a copy, tries the change on another copy, and only then changes your data. If that fails, your data is left as it was, `docker compose logs` says why, and you can go back to the earlier `compose.yaml`.

### Backups

The server backs itself up while it runs: once when it first starts, then every night at 03:00. It keeps the last 7 days and one backup of each of the 4 weeks before, and once a week it opens one to see that it can be restored.

A backup holds the shared workspaces, the accounts and the settings. Whoever has the file can read your collections. Passwords, sign-in keys and sealed secrets cannot be read from it: the server's keys are inside only wrapped with the **recovery code** that `setup` showed. Keep that code somewhere else than the server. A server set up before this release has none yet, so make one:

```sh
docker compose exec server apivo-server recovery-code
```

**Keep copies away from the server.** Backups in the data volume are lost together with the disk. Any of these will do:

- In the app, under **Operations**, turn on **Download one copy to this computer every day**.
- Fetch one from a script, for example from `cron` on another machine:

  ```sh
  docker compose exec -T server apivo-server backup --to - > team.apivobackup
  ```

- Have the server write them to another disk. Make a folder there for it (`sudo mkdir /mnt/backups && sudo chown 65532:65532 /mnt/backups`), add `- /mnt/backups:/backups` under `volumes` in `compose.yaml`, add this to `server.yaml` and run `docker compose up -d`:

  ```yaml
  backup:
    dir: /backups
  ```

Under `backup:` you can also set `at`, `days` and `weeks`, or write `backup: off`; then no old backup is removed either. The time is UTC unless you add `TZ: Europe/Berlin` (your zone) under `environment` in `compose.yaml`.

```sh
docker compose exec server apivo-server backup                                     # one now
docker compose exec server apivo-server check-backup /data/backups/<file>          # can it be restored?
docker compose cp server:/data/backups/. ./backups                                 # copy them all out
```

### Restore

A restore only goes into an empty data folder. It never writes over a server, so to go back on the same machine, first copy the backup you want **out of the volume**, then delete the volume. `docker compose down -v` deletes the backups kept in it too.

On a new machine, or after `docker compose down -v`, with the same `compose.yaml`:

```sh
sudo chown 65532 team.apivobackup    # the server runs as this user and has to read the file
docker compose run --rm -v "$PWD/team.apivobackup":/restore.apivobackup:ro server restore /restore.apivobackup
docker compose up -d
```

It asks for the recovery code. Then:

- Everyone signs in again. What the team changed after the backup was made is sent again by their apps once they do, as long as it is still on their machines.
- Accounts and API keys are as they were in the backup, so one you turned off or revoked since works again. `restore` lists them for you to check; add `--revoke-keys` to revoke every key.
- Without the recovery code everything still comes back, but the server gets new keys: two-factor sign-in is off for everyone, and each person connects with the new invite link.
- The address is the one in the backup. If this machine has another, change `address` in `server.yaml` as shown above and get a new link with `docker compose run --rm server invite`.
- A backup does not hold files that `server.yaml` only names, such as your own certificate or the password of the mail server. `restore` lists the ones that are missing; put them back before you start the server.

### Take a workspace out

`export` writes a shared workspace as the folder of YAML files the app opens, with or without a server:

```sh
docker compose exec server apivo-server export "Shop" --to /data/export-shop
docker compose cp server:/data/export-shop ./shop
docker run --rm -v apivo_data:/data alpine rm -r /data/export-shop    # the copy left on the server
docker compose exec server apivo-server export "Shop" --to /data/export-old --from /data/backups/<file>
```

`--from` reads a backup file instead of the running server.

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

Each release also has the program by itself, `apivo-server-linux-amd64` and `apivo-server-linux-arm64`. It needs no library on the machine. Check it against `SHA256SUMS.txt`, then, on a machine with systemd:

```sh
chmod +x apivo-server-linux-amd64
sudo ./apivo-server-linux-amd64 install
```

`install` asks who will use the server (only you, your network, or the Internet), your username and a password. It copies itself to `/usr/local/bin/apivo-server`, adds a service that starts by itself and runs as its own user `apivo`, keeps the data in `/var/lib/apivo`, and ends with the invite link and the recovery code. It does not change your firewall.

Running `install` again, for example with the program of a newer release, keeps the data and renews the program and the service. Run it again after you change `backup.dir` too, so the service is allowed to write there.

Run the other commands as the service's user:

```sh
sudo -u apivo apivo-server status
sudo -u apivo apivo-server member add linh
journalctl -u apivo-server               # logs
sudo systemctl disable --now apivo-server   # stop it and keep the data
```

To move a server to a new machine, restore the backup first and install afterwards: `sudo ./apivo-server-linux-amd64 restore team.apivobackup`, then `sudo ./apivo-server-linux-amd64 install`.

Without systemd, run `apivo-server setup` once and then `apivo-server serve`. A program built from this repository on macOS installs itself for your user with `apivo-server install`, without `sudo`; it runs while you are logged in.

`server.yaml` in the data folder holds the settings, such as `listen`, `address`, your own certificate (`tls: files`) or how long history is kept. Restart the server after editing it.
