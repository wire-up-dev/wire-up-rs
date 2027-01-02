<img alt="Wire Up" src="resources/images/logo-icon.svg" width="48" height="48">

# Wire Up for Rust

**Wire Up** is an open-source, self-hosted CMS for developers who build websites for clients. This repository is the Rust port: the same product rebuilt on [Laravel for Rust](https://laravel.com/rust), with an Inertia and Vue admin and server-rendered MiniJinja pages for the public site. It ships as a single binary that updates itself from signed releases.

The PHP app at [wire-up-dev/wire-up](https://github.com/wire-up-dev/wire-up) stays the main product until this port has its MCP server, the last piece it's missing. A site moves from the PHP app to this one with an export bundle, accounts and all.

### [wire-up.dev](https://wire-up.dev)

The live site has a tour of the [features](https://wire-up.dev/features), the [block catalogue](https://wire-up.dev/blocks) and the [guides](https://wire-up.dev/guides). It describes the PHP app, which has the same features apart from the gaps listed under Status.

---

## Status

See [CHANGELOG.md](CHANGELOG.md) for the latest release and what each one changes.

- Done: content model, public site, sign-in with two-factor and passkeys, the admin editors, media, forms and inbox, shop and bookings, self-update, backups, analytics and moving whole sites from the PHP app. Every PHP admin page has a Rust version except Remote MCP and the AI assistant.
- Waiting for Laravel for Rust's MCP support: the MCP server, local and remote. `/mcp` answers 501 until then.
- Not coming: the PHP app's in-admin AI assistant. An agent connected over MCP does the same work.

## Key features

- **Block-based page builder:** 27 content blocks with a live desktop, tablet and mobile preview.
- **Drafts and history:** prepare changes to a live page, share them by link and publish when ready; every saved version can be restored. Unsaved edits are autosaved privately and come back when you return.
- **Records and content types:** your own content types and fields, defined in the admin, with public detail pages and categories.
- **Shop and bookings:** products sold through Stripe Checkout, subscriptions, and bookings for services with weekly availability, a calendar feed and reminders.
- **Forms and inbox:** contact and newsletter forms that land in an inbox, with automatic replies, webhooks, and Mailchimp, Kit or Buttondown.
- **Media library:** crops, SVG sanitising, WebP versions, Pexels import, and signed image URLs with a transform cache.
- **Design settings:** colour presets and tokens, light and dark schemes with their own logos, fonts, layout options, page transitions and site-wide custom CSS. The Google fonts a site uses are copied to its own server (`wireup:fonts:fetch`; turn it off with `WIREUP_LOCAL_FONTS=false`).
- **Multi-language:** publishing per language and owner-editable interface translations.
- **Users, roles and members:** per-action abilities, two-factor authentication, passkeys, member accounts and members-only content.
- **SEO and AI discoverability:** meta tags, JSON-LD, `sitemap.xml`, `robots.txt`, `llms.txt`, `llms-full.txt`, RSS feeds, and Markdown versions of pages for agents that send `Accept: text/markdown`.
- **Self-updating:** each update checks the release signature, dumps the database first and puts the old version back if anything fails.
- **Backups:** daily or weekly backups of the database and media, optionally copied to S3-compatible storage.

## Built with

- **[Laravel for Rust](https://laravel.com/rust)**: routing, ORM, queues, scheduler, mail and storage
- **[Inertia](https://inertiajs.com)** with **[Vue 3](https://vuejs.org)** and TypeScript for the admin
- **[MiniJinja](https://github.com/mitsuhiko/minijinja)** templates for the public site
- **[Tailwind CSS v4](https://tailwindcss.com)** and **[Vite+](https://viteplus.dev)** for the frontend
- **[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)** for test coverage

## Requirements

For development:

- Rust 1.99 or newer
- [Bun](https://bun.sh) 1.4 or newer, and Node.js 22.18+ or 24.11+ to run the frontend tools
- SQLite (built in) or MySQL

On a server:

- Linux on x86_64 or aarch64
- SQLite, or MySQL or MariaDB. MySQL backups need `mysqldump` and `mysql`.
- `ssh-keygen` (part of OpenSSH) to check release signatures
- A reverse proxy for HTTPS, such as Caddy or nginx
- A process manager that restarts the app when it stops, such as systemd

## Development

```bash
git clone https://github.com/wire-up-dev/wire-up-rs.git
cd wire-up-rs
cp .env.example .env
bun install
cargo run -- wireup:install
bun run dev
```

`wireup:install` generates the app key, asks for the default language, creates the SQLite database, runs the migrations, adds the default roles and creates the first admin. Run without a terminal, it skips the admin; create one later with `wireup:admin`. `bun run dev` runs the app server, a queue worker and Vite together and restarts the server when Rust files change.

## Testing

```bash
cargo test
cargo coverage
```

The tests use the database in `DATABASE_URL`, SQLite by default. Set it to a MySQL database to run them there; each test works on its own numbered copy, so the user needs permission to create databases.

`cargo coverage` runs the whole suite under [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov). CI runs it on SQLite and MySQL, backs up and restores MySQL with its own tools, and fails if more lines go untested than the limit set in `.cargo/config.toml`. The limit only goes down: new code needs tests. To check the limit yourself, run `cargo coverage-run` once for each database and then `cargo coverage-report`. CI also runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and the frontend checks:

```bash
bun run types:check
bun run check
bun run build
```

Install the coverage tool once with `rustup component add llvm-tools-preview` and `cargo install cargo-llvm-cov`.

## Deployment

Each release is a `wireup-<platform>.tar.gz` archive holding the `wireup` binary, the built frontend in `public/build` and the templates in `resources/views`. The app reads those folders from disk, so keep them next to the binary.

1. Download the archive for your platform with `SHA256SUMS` and `SHA256SUMS.sig`, check the signature against the release key in `config/allowed_signers`, check the archive, and unpack it into the site's folder:

    ```bash
    tag=v0.7.0
    base=https://github.com/wire-up-dev/wire-up-rs/releases/download/$tag
    curl -fsSLO $base/wireup-x86_64-linux.tar.gz -O $base/SHA256SUMS -O $base/SHA256SUMS.sig
    curl -fsSL https://raw.githubusercontent.com/wire-up-dev/wire-up-rs/$tag/config/allowed_signers -o allowed_signers
    printf '%s\n%s' "$tag" "$(cat SHA256SUMS)" | ssh-keygen -Y verify -f allowed_signers -I release@wire-up.dev -n wireup-release -s SHA256SUMS.sig
    sha256sum -c --ignore-missing SHA256SUMS
    tar -xzf wireup-x86_64-linux.tar.gz
    ```

    The signature check should say `Good "wireup-release" signature` for the key `SHA256:zVxaiSpsQds80iz2tFMdzrKVeAS5jrAq/WoeF5bKWu0`. Updates repeat both checks by themselves.
2. Create `.env` from `.env.example`. Set `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL` and `DATABASE_URL`. Keep `CACHE_STORE` and `QUEUE_CONNECTION` on `database` (or Redis): the installer refuses a cache or queue that stays inside one process, because updates and the scheduler would never see each other's work. The app listens on `127.0.0.1:8000`; change it with `SERVER_HOST` and `SERVER_PORT`.
3. Run the installer:

    ```bash
    ./wireup wireup:install
    ```

4. Run two processes under your process manager, each with `Restart=always`, and the scheduler from cron:

    ```bash
    ./wireup
    ./wireup queue:work
    ```

    ```cron
    * * * * * cd /home/wireup/sites/example && MALLOC_ARENA_MAX=2 flock -n /run/lock/wireup-schedule-example.lock ./wireup schedule:run >> /dev/null 2>&1
    ```

    The first process serves the site and the second sends mail, webhooks and newsletter sign-ups. The cron entry runs the scheduled tasks every minute, and starts backups, imports and updates in a process of their own that exits when they're done, so nothing sits in memory between runs. `flock` keeps a slow run from piling up behind the next minute's. Run everything as the user that owns the site's folder. On Linux, set `MALLOC_ARENA_MAX=2` in the environment: it keeps memory near 110 MB while a burst of images is generated, instead of about 170 MB.

    A new site idles at about 36 MB: 28 MB for the web process and 8 MB for the queue worker. A live site uses about 40 to 70 MB.

    With systemd, one template per process serves every site on the server. For sites in `/home/wireup/sites/<site>`, `/etc/systemd/system/wireup-web@.service`:

    ```ini
    [Unit]
    Description=Wire Up %i (web)
    After=network.target

    [Service]
    User=wireup
    Group=wireup
    WorkingDirectory=/home/wireup/sites/%i
    ExecStart=/home/wireup/sites/%i/wireup
    Restart=always
    RestartSec=1
    Environment=MALLOC_ARENA_MAX=2

    [Install]
    WantedBy=multi-user.target
    ```

    `wireup-queue@.service` is the same apart from the description and `ExecStart=/home/wireup/sites/%i/wireup queue:work`. Start a site with `systemctl enable --now wireup-web@example wireup-queue@example`, and add its cron entry to the `wireup` user's crontab.

5. Point your reverse proxy at the app. Behind Cloudflare or another proxy, set `TRUSTED_PROXIES=*` (or the proxy's address ranges) so rate limits, the activity log and the visitor count see visitors' real addresses.

### Updating

The scheduler checks GitHub releases daily (`wireup:check`). When a new one is out, **Settings → System → Updates** shows it with the release notes.

- **From the admin:** Settings → System → Updates → *Update now*.
- **From the command line:** `./wireup wireup:update`, with `--tag=vX.Y.Z` or `--force`.
- **Automatically:** turn on *Automatic updates* on Settings → System → Updates.

An update checks the release's `SHA256SUMS.sig` against `config/allowed_signers` with `ssh-keygen` and refuses anything unsigned. It then downloads the archive and checks it against the signed checksum, dumps the database to `storage/app/backups`, swaps in the new binary, frontend and templates, and runs the migrations. If the swap or a migration fails, the old files come back, and the database is restored when the migrations had already changed it. The running processes notice the new binary within a few seconds and restart, so the site never goes into maintenance mode. Each restart refuses new connections for about 200 ms while the new process starts listening, so a visitor may briefly see your proxy's 502 page.

Only one update runs at a time per server, so several sites on one machine update one after another. An update needs 500 MB of free disk space.

### Backups

`./wireup wireup:backup:create` writes `storage/app/backups/backup-<date>-manual.zip` with the database, the uploaded files and a manifest. Automatic backups are off by default and are turned on in **Settings → System → Backups**, where you can also add an S3-compatible bucket (Cloudflare R2, Backblaze B2, Amazon S3 and others) for off-site copies.

```bash
./wireup wireup:backup:restore backup-<date>-automatic.zip
./wireup wireup:backup:fetch backup-<date>-automatic.zip
```

`fetch` downloads a copy from the off-site bucket, for when the server is gone. Keep your `APP_KEY` safe outside the backups: saved API keys only work with the key they were saved under.

### Moving a site

A whole site travels as one zip bundle, from **Settings → System → Export / Import** or from the command line:

```bash
./wireup wireup:export --path=/tmp/site.zip
./wireup wireup:import /tmp/site.zip --dry-run
```

The bundle format is the same as the PHP app's, so a site exported from PHP Wire Up (v0.10.3 or later for everything below) imports here. A plain bundle carries the content, media and settings. With `--with-secrets` it also carries API keys and mail credentials, user accounts and roles with their passwords, two-factor and passkeys, the inbox, revisions, the activity log, visitor stats, orders, subscriptions, bookings, webhooks and access tokens. Keep such a bundle private.

An import replaces the current site. When the bundle carries accounts, they replace every account here and everyone is signed out, so sign in again with your account from the bundle. Only owners and developers can import accounts from the admin.

### Releasing

Bump the version in `Cargo.toml` and rename `## Unreleased` in `CHANGELOG.md` to `## vX.Y.Z — YYYY-MM-DD`, then tag and push:

```bash
git tag -s vX.Y.Z -m vX.Y.Z
git push --follow-tags
```

The `release` workflow builds both Linux archives and a draft release with `SHA256SUMS`, using the tag's `CHANGELOG.md` section as the release notes, and refuses a tag that has no section. Then sign and publish it:

```bash
scripts/sign-release.sh vX.Y.Z
```

Sites are offered a release once its signature is published.

## Built by Raz Iacob

Wire Up is built and maintained by [Raz Iacob](https://raziacob.com). If you'd like a Wire Up site built for you, an existing site moved off WordPress, or hosting and care for a site you already run, see [raziacob.com](https://raziacob.com).

## License

Wire Up is open-source software licensed under the [MIT license](LICENSE.md).
