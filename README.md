# slimfeed

A small self-hosted feed reader. It pulls posts from Hacker News, Lemmy, RSS and other public sources into one page.

## Why this exists

I built this to learn low-level development. My machines do not have much RAM, and most JavaScript stacks I tried used a lot of it just to sit idle. So the server is written in Rust. It is a single binary, it uses SQLite in a file, and it does not need Node.js at runtime. The web UI is built ahead of time and stored inside the binary.

## Features

- User accounts with password login.
- Each user picks their own sources (connectors) and settings.
- Fetch on demand with one button, or on a schedule (every 30 minutes by default). Unchanged sources answer 304 to conditional requests, so scheduled fetches stay cheap.
- Add your own sources: extra instances of any connector with settings (a second RSS feed, another Lemmy instance), OPML import/export, and feed autodiscovery from a website URL with preview.
- Per-source fetch health: last success, last error, consecutive failures.
- Reading state: read/save/hide with keyboard (j/k/o/r/s/h), search, filters, sort by score, pagination, discussion links, cross-source dedupe, and hide rules. Unsaved items are pruned after 90 days by default.
- Thumbnails, a daily digest of top items, a cozy Snug Rounded theme (warm cream, sage/blush pastels, pillow corners, warm dark variant), and an installable PWA shell.
- Outbound RSS of your feed plus a feed-only token for other readers. The token reads the outbound RSS and nothing else.
- Optional public front page showing one account's feed without login.
- Local AI, no model download: story clustering, "for you" taste ranking from saved/read items, and semantic search, all from hashed token/trigram embeddings computed in-process.
- One binary. The web UI is built into it.
- Data is stored in a single SQLite file.
- No API keys needed for any source.

## System requirements

Runtime: one binary plus a writable directory for the SQLite file. No
Node.js, no database server, no API keys. SQLite and the web UI are
built into the binary. Linux on x86_64 or aarch64; build for the same
OS and CPU type as the machine that will run it.

Measured on the release build (build VM, 10,000 seeded items): idle
about 11 MB RSS, fetch peak about 15 MB fetching all connectors, cold
start about 23 ms, binary about 11 to 14 MB depending on platform,
database about 2.7 MB per 10,000 items. Unsaved items are pruned after
90 days by default, so disk use levels off; budget roughly 100 MB free
for binary, database, and growth (estimate).

| Resource | Minimum | Recommended |
| --- | --- | --- |
| RAM allocation | 64 MB | 128 MB single user, 256 MB comfortable |
| CPU | 1/8 OCPU (small free-tier VM) | 1 vCPU |
| Disk | 50 MB free | 100 MB free |
| Network | outbound HTTPS to your sources | same |

RAM tiers, honestly: reading and fetching fit in about 15 MB, so a
32 MB cap covers normal use, but password hashing is the peak. Argon2
uses about 19 MB while a login runs; hashes are serialized on one
dedicated thread (queue of 16, then `429`), so concurrent logins queue
instead of multiplying memory, and peak during hashing measured about
56 MB under a login storm. That is why 64 MB is the minimum allocation
and 128 MB the recommendation: a hard 32 MB cap can kill the process
mid-login. The systemd example below uses `MemoryMax=256M`.

CPU: on a 1/8 OCPU free-tier VM, feed throughput is estimated at
60 to 85 requests per second for 50-item pages, far above single-user
reading. Logins are deliberately slow (Argon2) and serialized, about
one per second. Fetching is bounded at 4 upstream requests at once
with a 2 MB cap per response body, and unchanged sources answer 304
to conditional requests, so scheduled fetches use little bandwidth.

## Build requirements

- [Rust](https://rustup.rs) (stable)
- [bun](https://bun.sh)
- Google Chrome, only for the end-to-end test

SQLite is bundled, so you do not need to install it.

Building needs far more than running: a single-core release build
measured about 523 MB peak RAM, and on a 1 GB free-tier VM it is
estimated at 45 to 60 minutes with out-of-memory risk at default
parallelism. Build on a bigger machine or in CI and copy the binary
over; see "Build somewhere else" below.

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

Note: the web UI is copied into the binary at compile time. If you run `cargo build` before `bun run build`, the server will reply "frontend not built". Build the frontend again and rebuild the binary whenever you change the UI.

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

Open http://localhost:5173. The dev server forwards `/api` and `/healthz` to the backend, and the UI reloads when you edit it.

To format the code, run `cargo fmt` for the backend and `bun run format` in `frontend/` for the frontend. `bun run lint` checks the frontend formatting without changing files.

One command runs everything CI runs: formatting check, Clippy with warnings as errors, backend tests, and the frontend lint, type check, and unit tests.

```bash
make check
```

## Configuration

Set these environment variables before starting the server.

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

The server fits on machines with less than 750 MB of RAM, like a small VPS, a free-tier cloud VM, or a Raspberry Pi.

These numbers come from one quick run of the release build on a Mac (Apple Silicon) with an in-memory database. They are not a formal benchmark.

| What | Size |
| --- | --- |
| Binary, with the web UI inside | about 11 MB |
| Built web UI | about 196 KB |
| Memory when idle | about 10 MB |
| Memory after 600 requests | about 11 MB |
| Memory after one register or login | about 31 MB |
| Memory after 8 logins at the same time | hashes queue one at a time, see below |

Password hashing (argon2) uses about 19 MB per login while it runs. That is the main thing that makes memory grow, so hashes run one at a time: extra logins queue (up to 16 waiting, then
`429`) instead of allocating. Login and register attempts are limited to
10 per username per 5 minutes. Fetching is bounded too: 4 upstream
requests at once across manual fetch, scheduled fetch, and discovery,
with a 2 MB cap per response body. Manual fetches have a 30-second
cooldown per user; scheduled fetches do not. Per-user caps: 200
connector instances, 100 hide rules, 500 entries per OPML import.

The frontend's `node_modules` folder is about 180 MB on disk, but it is only needed to build the UI. Nothing from it runs on the server.

### Build somewhere else

Compiling Rust and running `bun install` can use more than 750 MB. Build on a bigger machine or in CI with the same OS and CPU type, then copy the one file:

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

`StateDirectory` creates `/var/lib/slimfeed` for the database. `MemoryMax=256M` is an example cap. Raise it if many people log in at once.

Tips:

- `RUST_LOG=warn` cuts log output.
- Put HTTPS in front of it with a reverse proxy, such as Caddy, and set `COOKIE_SECURE=1` when you do.

## Connectors

Hacker News, Lemmy (lemmy.world) and BBC News are turned on for new users. Turn others on from the dashboard. Some connectors have a setting you can change.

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

Each fetch gets up to 20 items per connector. A connector that takes longer than 20 seconds is skipped for that run. Reddit often blocks requests without login and returns 403.

Connector settings are declared as typed fields in the registry. The dashboard renders a form from those fields, and the API rejects unknown keys and malformed values, so a typo cannot silently fall back to a default.

To add a connector, add an entry in `src/connectors/registry.rs`, declaring any settings with `.fields(...)`. If it needs a new API format, add an `Engine` in `src/connectors/mod.rs` and a parser in `src/parsers.rs`.

## API

The web UI uses a JSON API. You can call it yourself. Login sets a `session` cookie that lasts 7 days.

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

End-to-end test. This needs Google Chrome. Start the backend with private fetch allowed, because the test serves its own RSS feed on localhost:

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

To test the release binary instead of the dev server, start it with `ALLOW_PRIVATE_FETCH=1` and run:

```bash
cd frontend
BASE_URL=http://127.0.0.1:3000 bun run test:e2e
```

## Changing the API

The frontend types are generated from the backend. After you change an API route or type, run:

```bash
cd frontend
bun run gen:api
```

This updates `frontend/openapi.json` and `frontend/src/lib/api/schema.d.ts`. `cargo test` fails if `openapi.json` is out of date.

## Next steps

- [ ] **Connector catalog in the database.** Store connector definitions in a `connectors` table that is synced from `registry.rs` at startup. Each user's row only holds what they changed. New users and new connectors get defaults without copying rows for every user. Retired connectors disappear cleanly.
- [ ] **Benchmark harness.** Add a cargo example that starts the release server, sends load against a local mock RSS feed, and records latency and memory over time. This turns the numbers above into repeatable results and shows how memory grows with parallel logins.
- [ ] **Public front page.** Let logged-out visitors see a read-only feed from one account set by a `DEFAULT_USER` variable, instead of being sent to the login page. The plan was written for the old server-rendered pages, so it needs a small public API route and an SPA page now.
- [x] **Finish rusqlite_migration.** Done. Migrations run on startup, and old databases are upgraded once. Possible follow-ups:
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
