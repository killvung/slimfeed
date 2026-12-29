# slimfeed

A small self-hosted feed reader. It pulls Hacker News, Lemmy, RSS, and other public sources into one page.

## Why this exists

I built this to learn low-level development. My machines have little RAM, and most JavaScript stacks I tried used a lot of it at idle. So the server is Rust: one binary, SQLite in a file, no Node.js at runtime. The web UI is built ahead of time and stored inside the binary.

## Features

- User accounts with password login. Each user picks their own sources (connectors) and settings.
- Fetch with one button or on a schedule (every 30 minutes by default). Unchanged sources answer 304 to conditional requests, so scheduled fetches stay cheap.
- Add your own sources: extra instances of any connector (a second RSS feed, another Lemmy instance), OPML import/export, feed autodiscovery from a website URL with preview.
- Per-source fetch health: last success, last error, consecutive failures.
- Read/save/hide with keyboard (j/k/o/r/s/h), search, filters, sort by score, pagination, discussion links, cross-source dedupe, hide rules. Unsaved items are pruned after 90 days by default.
- Thumbnails, a daily digest, and an installable PWA shell.
- Utilitarian Rounded theme (white, gray meta, blue links, flat, rounded rows, system sans, no bundled font) with light and dark variants. Feed density toggle: Compact, Classic (default), Card, persisted per browser. Clicking a source chip solo-filters the feed to that source.
- Outbound RSS plus a feed-only token for other readers. The token reads the outbound RSS and nothing else.
- Optional public front page: one account's feed, no login.
- Local AI, no model download: story clustering, "for you" taste ranking from saved/read items, semantic search. All from hashed token/trigram embeddings computed in-process.

## System requirements

One binary plus a writable directory for the SQLite file. No Node.js,
no database server, no API keys. SQLite and the web UI are built in.
Linux on x86_64 or aarch64. Build for the OS and CPU type that will
run it.

Measured, release build on the build VM with 10,000 seeded items: idle
about 11 MB RSS, fetch peak about 15 MB, cold start about 23 ms, binary
11 to 14 MB by platform, database about 2.7 MB per 10,000 items.
Unsaved items are pruned after 90 days by default, so disk use levels
off. Budget roughly 100 MB free (estimate).

| Resource | Minimum | Recommended |
| --- | --- | --- |
| RAM allocation | 64 MB | 128 MB single user, 256 MB comfortable |
| CPU | 1/8 OCPU (small free-tier VM) | 1 vCPU |
| Disk | 50 MB free | 100 MB free |
| Network | outbound HTTPS to your sources | same |

Password hashing sets the RAM floor. Reading and fetching fit in about
15 MB, so a 32 MB cap covers normal use. Argon2 uses about 19 MB per
login. Hashes run on one dedicated thread (queue of 16, then `429`), so
concurrent logins queue instead of multiplying memory. Peak during
hashing measured about 56 MB under a login storm. Hence 64 MB minimum,
128 MB recommended: a hard 32 MB cap can kill the process mid-login.
The systemd example below uses `MemoryMax=256M`.

CPU: on a 1/8 OCPU free-tier VM, feed throughput is an estimated 60 to
85 requests per second for 50-item pages, far above single-user reading.
Logins are slow by design (Argon2) and serialized, about one per second.
Fetching caps at 4 upstream requests at once and 2 MB per response body.
Unchanged sources answer 304, so scheduled fetches use little bandwidth.

## Build requirements

- [Rust](https://rustup.rs) (stable)
- [bun](https://bun.sh)
- Google Chrome, only for the end-to-end test

SQLite is bundled. Do not install it.

Building needs far more than running. A single-core release build
measured about 523 MB peak RAM. On a 1 GB free-tier VM it takes an
estimated 45 to 60 minutes and can run out of memory at default
parallelism. Build on a bigger machine or in CI, copy the binary over.
See "Build somewhere else" below.

## Quick start

Build the frontend first, then the binary:

```bash
cd frontend
bun install
bun run build
cd ..
cargo build --release
./target/release/slimfeed
```

Open http://127.0.0.1:3000, register an account, and click "Fetch now".

Passwords must be at least 12 characters. Registration closes after the
first account; set `ALLOW_REGISTRATION=1` to keep it open for more users.

The web UI is copied into the binary at compile time. Run `cargo build` before `bun run build` and the server replies "frontend not built". After any UI change, rebuild the frontend, then the binary.

## Development

Run the backend and the frontend in two terminals.

Terminal 1, the backend (port 3000):

```bash
cargo run
```

Terminal 2, the frontend dev server:

```bash
cd frontend
bun install
bun run dev
```

Open http://localhost:5173. The dev server forwards `/api` and `/healthz` to the backend. The UI reloads on edit.

Format with `cargo fmt` (backend) and `bun run format` in `frontend/`. `bun run lint` checks frontend formatting without changing files.

`make check` runs everything CI runs: formatting, Clippy with warnings as errors, backend tests, frontend lint, type check, unit tests.

```bash
make check
```

## Configuration

Set these before starting the server.

| Variable | Default | What it does |
| --- | --- | --- |
| `DB_PATH` | `feeds.db` | Path to the SQLite file. It is created if missing. |
| `HOST` | `127.0.0.1` | Address to listen on. Use `0.0.0.0` to allow other machines. |
| `PORT` | `3000` | Port to listen on. |
| `ALLOW_PRIVATE_FETCH` | off | Set to `1` to let sources fetch from localhost or private IPs. Only use this on a trusted setup. |
| `FETCH_INTERVAL_SECS` | `1800` | Scheduled fetch period for all users. `0` disables it. |
| `RETENTION_DAYS` | `90` | Unsaved items older than this are pruned after a fetch. `0` keeps everything. |
| `DEFAULT_USER` | unset | Username whose feed is public on the front page and at `/api/public/feed`. |
| `COOKIE_SECURE` | off | Set to `1` when serving over HTTPS. Leave it off for plain http on localhost. |
| `ALLOW_REGISTRATION` | off | Set to `1` to keep registration open after the first account. Off means the first account registers, then registration closes. |
| `RUST_LOG` | `slimfeed=info` | Log level. Request logs record method and path only, never query strings. |

Example:

```bash
PORT=8080 DB_PATH=data.db ./target/release/slimfeed
```

## Running on small machines

The server fits machines under 750 MB of RAM: a small VPS, a free-tier cloud VM, a Raspberry Pi.

One quick run, release build on a Mac (Apple Silicon), in-memory database. Not a formal benchmark.

| What | Size |
| --- | --- |
| Binary, with the web UI inside | about 11 MB |
| Built web UI | about 196 KB |
| Memory when idle | about 10 MB |
| Memory after 600 requests | about 11 MB |
| Memory after one register or login | about 31 MB |
| Memory after 8 logins at the same time | hashes queue one at a time, see below |

Argon2 hashing uses about 19 MB per login. It drives memory growth, so
hashes run one at a time. Extra logins queue (16 waiting, then `429`)
instead of allocating. Login and register attempts cap at 10 per
username per 5 minutes. Fetching caps at 4 upstream requests at once
across manual fetch, scheduled fetch, and discovery, 2 MB per response
body. Manual fetches have a 30-second cooldown per user. Scheduled
fetches do not. Per-user caps: 200 connector instances, 100 hide rules,
500 entries per OPML import.

`node_modules` is about 180 MB on disk. It only builds the UI. Nothing
from it runs on the server.

### Build somewhere else

Compiling Rust and running `bun install` can pass 750 MB. Build on a bigger machine or in CI, same OS and CPU type, then copy the one file:

```bash
scp target/release/slimfeed server:
```

Then on the server:

```bash
HOST=0.0.0.0 DB_PATH=/var/lib/slimfeed/feeds.db ./slimfeed
```

### Run it with systemd

Copy the binary to `/usr/local/bin/slimfeed` and save this as `/etc/systemd/system/slimfeed.service`:

```ini
[Unit]
Description=slimfeed
Wants=network-online.target
After=network-online.target

[Service]
ExecStart=/usr/local/bin/slimfeed
Environment=HOST=0.0.0.0
Environment=DB_PATH=/var/lib/slimfeed/feeds.db
Environment=RUST_LOG=warn
DynamicUser=yes
StateDirectory=slimfeed
MemoryMax=256M
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Start it:

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now slimfeed
```

`StateDirectory` creates `/var/lib/slimfeed` for the database. `MemoryMax=256M` is an example cap. Raise it for many simultaneous logins.

Tips:

- `RUST_LOG=warn` cuts log output.
- Put HTTPS in front of it with a reverse proxy, such as Caddy, and set `COOKIE_SECURE=1` when you do.

## Connectors

Hacker News, Lemmy (lemmy.world), and BBC News are on for new users. Turn others on from the dashboard. Some have a setting you can change.

| Id | Source | Setting | On by default |
| --- | --- | --- | --- |
| `lemmy` | Lemmy (lemmy.world) | `instance` | yes |
| `lemmy_shitjustworks` | Lemmy (sh.itjust.works) | `instance` | |
| `hackernews` | Hacker News front page | | yes |
| `mastodon` | Mastodon public timeline (Fosstodon) | `instance` | |
| `bluesky` | Bluesky post search | `query` | |
| `lobsters` | Lobsters hottest | | |
| `devto` | Dev.to latest articles | | |
| `github` | GitHub repository search | `query` | |
| `stackexchange` | Stack Overflow newest activity | | |
| `wikipedia` | Wikipedia recent changes | | |
| `arxiv` | arXiv search | `query` | |
| `openalex` | OpenAlex recent works | | |
| `discourse` | Discourse forum (meta.discourse.org) | `instance` | |
| `rss_bbc` | BBC News RSS | `url` | yes |
| `rss_npr` | NPR RSS | `url` | |
| `rss_aljazeera` | Al Jazeera RSS | `url` | |
| `rss_guardian` | The Guardian RSS | `url` | |
| `rss_googlenews` | Google News RSS | `url` | |
| `rss_youtube` | YouTube channel RSS | `url` | |
| `custom_rss` | Any RSS or Atom feed | `url` | |
| `reddit` | Reddit subreddit (experimental) | `subreddit` | |

Each fetch gets up to 20 items per connector. A connector over 20 seconds is skipped for that run. Reddit often blocks logged-out requests with 403.

Connector settings are typed fields in the registry. The dashboard renders a form from them. The API rejects unknown keys and malformed values, so a typo cannot silently fall back to a default.

To add a connector, add an entry in `src/connectors/registry.rs` and declare settings with `.fields(...)`. New API format: add an `Engine` in `src/connectors/mod.rs` and a parser in `src/parsers.rs`.

## API

The web UI uses a JSON API. Call it yourself if you like. Login sets a `session` cookie, valid 7 days.

| Method | Path | Notes |
| --- | --- | --- |
| POST | `/api/auth/register` | Body: `{"username", "password"}`. Logs you in. |
| POST | `/api/auth/login` | Body: `{"username", "password"}` |
| POST | `/api/auth/logout` | |
| GET | `/api/me` | Current user |
| GET | `/api/connectors` | Your connectors, settings, and fetch health |
| POST | `/api/connectors` | Create an instance: `{"connector_id": "custom_rss", "name": "My Blog", "config": {"url": "..."}}` |
| PATCH | `/api/connectors/{id}` | Body: `{"enabled": true, "config": {...}, "name": "..."}`. All fields optional. |
| DELETE | `/api/connectors/{id}` | Delete a user-defined instance and its items |
| POST | `/api/connectors/import/opml` | Body: `{"opml": "..."}`. Returns created/skipped/invalid counts. |
| GET | `/api/connectors/export/opml` | Your RSS sources as an OPML subscription list |
| POST | `/api/discover` | Body: `{"url": "https://blog.example"}`. Returns feed candidates declared by the page. |
| POST | `/api/discover/preview` | Body: `{"url": "...feed.xml"}`. Returns the first items. |
| GET | `/api/feed?limit=50&offset=0&q=rust&unread=true&sort=score` | Newest first by publication time (or `sort=score`, `sort=taste`; add `mode=semantic` for embedding search). Max limit is 500, max offset is 5000. `published_at` and `fetched_at` are epoch seconds; `score` is the source-native score or `null`. |
| PATCH | `/api/items/{source_id}/{external_id}` | Body: `{"read": true, "saved": true, "hidden": true}`. All fields optional. |
| GET/POST | `/api/rules` | Hide rules matching title or author |
| DELETE | `/api/rules/{id}` | Delete a rule |
| GET | `/api/digest?hours=24` | Top items from the look-back window |
| POST | `/api/token` | Create/rotate your feed-only token (shown once). Session cookie required; the token itself cannot call this. |
| GET | `/api/feed.xml?token=...` | Your feed as outbound RSS |
| GET | `/api/public/feed` | The `DEFAULT_USER` feed, no login |
| GET | `/api/clusters?hours=72` | Near-duplicate story groups by embedding similarity |
| POST | `/api/fetch` | Fetch all enabled connectors now |
| GET | `/api/status` | Item, user and connector counts |
| GET | `/healthz` | Returns `ok` |
| GET | `/api/openapi.json` | Full OpenAPI spec |

Example with curl:

```bash
curl -c jar.txt -H 'content-type: application/json' \
  -d '{"username":"me","password":"secret123456"}' \
  http://127.0.0.1:3000/api/auth/register

curl -b jar.txt -X POST http://127.0.0.1:3000/api/fetch
curl -b jar.txt 'http://127.0.0.1:3000/api/feed?limit=10'
```

Use `/api/auth/login` instead of `register` if the account already exists.

## Tests

Backend:

```bash
cargo test
```

Frontend unit tests and type check:

```bash
cd frontend
bun run test
bun run check
```

End-to-end test. Needs Google Chrome. Allow private fetch: the test serves its own RSS feed on localhost.

```bash
# terminal 1
ALLOW_PRIVATE_FETCH=1 ALLOW_REGISTRATION=1 cargo run

# terminal 2
cd frontend
bun run dev

# terminal 3
cd frontend
bun run test:e2e
```

Release binary instead of the dev server: start it with `ALLOW_PRIVATE_FETCH=1`, then run:

```bash
cd frontend
BASE_URL=http://127.0.0.1:3000 bun run test:e2e
```

## Changing the API

Frontend types are generated from the backend. After changing an API route or type, run:

```bash
cd frontend
bun run gen:api
```

This updates `frontend/openapi.json` and `frontend/src/lib/api/schema.d.ts`. `cargo test` fails if `openapi.json` is out of date.

## Next steps

- [ ] **Connector catalog in the database.** Store connector definitions in a `connectors` table synced from `registry.rs` at startup. Each user's row holds only what they changed. New users and connectors get defaults without copying rows per user. Retired connectors disappear cleanly.
- [ ] **Benchmark harness.** A cargo example that starts the release server, loads it against a local mock RSS feed, records latency and memory over time. Makes the numbers above repeatable. Shows memory growth under parallel logins.
- [ ] **Public front page.** Logged-out visitors see a read-only feed from one account set by `DEFAULT_USER`, not the login page. The plan predates the SPA, so it needs a small public API route and an SPA page.
- [x] **Finish rusqlite_migration.** Done. Migrations run on startup. Old databases upgrade once. Possible follow-ups:
  - Upgrade to newer `rusqlite` and `rusqlite_migration` versions.
  - Turn on SQLite foreign keys. The connector catalog work does this.

## Project layout

```
src/
  main.rs          server entry point
  config.rs        environment variables
  app/             HTTP routes, sessions, serving the web UI
  connectors/      list of sources and how to fetch each one
  parsers.rs       turns each source's response into feed items
  fetcher.rs       fetches all enabled connectors for a user
  db.rs            SQLite access
  auth.rs          passwords and sessions
  net.rs           blocks fetches to private addresses
  bin/gen_openapi.rs  prints the OpenAPI spec
migrations/        database schema
frontend/          SvelteKit web UI
tests/             backend integration tests
```

## License

MIT. See [LICENSE](LICENSE).
