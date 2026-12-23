# Flowly

[Bahasa Indonesia](README.md)

Track personal and small-business money in one place without mixing the two. Flowly runs on your own server.

![Flowly on a phone: overview, debts, and adding a transaction](docs/images/flowly.png)

Open Flowly to see how much money you have, where it is, and what most of it went to this month. The interface is designed for phones first, since expenses are easiest to record when they happen.

The interface is in Indonesian, and all amounts are in rupiah.

## What it does

- Separate Personal and Business spaces, each with its own accounts, categories, and reports
- Income, expenses, and transfers, with balances always calculated from the history
- Debts and monthly installments, including the amount left, due dates, and missed payments
- Monthly and yearly overviews
- CSV export
- Dark mode

Flowly does not connect to banks. Budgets, recurring transactions, and money owed to you are not available yet.

## Install

You need a Linux server with Git, Docker, and Docker Compose.

```sh
git clone https://github.com/reza0x5/flowly.git
cd flowly
cp .env.production.example .env
```

Edit `.env`:

- `POSTGRES_PASSWORD`: a long random value, for example from `openssl rand -hex 24`
- `FLOWLY_URL`: the exact address you will type in the browser, without a trailing slash

Then start it:

```sh
docker compose up -d --wait
```

Open the address and create your account right away. The first person to register becomes the owner, and registration closes after that.

### HTTPS

Flowly listens on `127.0.0.1:8080` and expects HTTPS in front of it. Tailscale Serve, Cloudflare Tunnel, or a reverse proxy such as Caddy will all work.

To use plain HTTP on a home network, set `ALLOW_INSECURE_HTTP=true` and `PUBLISH_ADDRESS=0.0.0.0`. Other people on that network could then read your password and financial data, so never expose this setup to the internet.

### Back up and restore

```sh
scripts/backup.sh
scripts/restore.sh backups/FILE.dump
```

Copy the files in `backups/` to another machine. The restore script asks for confirmation in Indonesian; type `ya` to continue.

### Update

```sh
scripts/backup.sh
git pull
docker compose pull app
docker compose up -d --wait
```

### Reset a password

```sh
docker compose exec app /app/flowly reset-password you@example.com
```

The [full guide](docs/INSTALL.md) covers more setups and common problems, in Indonesian.

## Privacy

Your data is stored on your server. Flowly has no analytics, and its pages load nothing from other servers.

The database is not encrypted, so anyone who controls the server can read it. Keep your backup files somewhere safe.

## Contributing

Flowly is built with Rust, Astro, and PostgreSQL. [CONTRIBUTING.md](CONTRIBUTING.md) is in Indonesian, but issues and pull requests in English are welcome. Please report security problems privately, as described in [SECURITY.md](SECURITY.md).

## License

[AGPL-3.0](LICENSE). You are free to use and modify Flowly. If other people use your modified version over a network, you must offer them its source code.
