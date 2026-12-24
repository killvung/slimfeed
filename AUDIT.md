# Rust slimfeed audit

Use when auditing, reviewing, or benchmarking Nic's slimfeed repo
(~/workspace/slimfeed): a single Rust binary, Axum + Tokio, rusqlite
(bundled SQLite), embedded SvelteKit SPA, 32MB per-app RAM cap, target
small OCI VM. Judge the code as it stands; do not treat commit messages,
prior reviews, or memory notes as evidence of quality.

## Run first, claim second

- `export PATH="$HOME/.cargo/bin:$PATH"`, then `make check` (fmt, clippy
  -D warnings, backend tests, frontend lint/check/test). Report exact counts.
- Playwright e2e needs Chrome; if absent say "not run", never imply coverage.
- Benchmark with ~/workspace/slimfeed-bench/bench.py against a release build
  and compare with REPORT-2026-12-24.md. Standing metrics: idle RSS, RSS
  after 1/8/32 logins vs the 32MB cap, feed/digest/clusters p50+p95 at
  concurrency 1 and 10 on a 10k-item DB, login throughput, fetch time and
  peak RSS, binary size, cold start, DB size per 10k items, error rate.
- Distinguish measured from estimated in every claim. Name the machine.

## Rust correctness and idiom

- Application code, not library code: concrete types, directness over
  speculative generality; enums over stringly typed states; invalid states
  unrepresentable (typed config, typed fetch errors).
- Errors: typed thiserror enums per module, `?` at boundaries, no error
  string matching. Panics are denial of service: grep unwrap/expect/indexing
  on input-derived values in request paths; reserve expect for proven
  invariants with a reason.
- Unsafe: inventory every block. Each needs a SAFETY comment stating the
  invariant and why callers uphold it. FFI (e.g. malloc_trim) wrapped in a
  small safe fn. Prefer deny(unsafe_code) with narrow exceptions.
- Release arithmetic wraps: check user-controlled sizes, limits, offsets for
  checked/saturating math; consider overflow-checks in release profile.
- Lints configured once (Cargo.toml [lints] or CI -D warnings), no blanket
  allow at crate root; narrow #[expect(..., reason)] over #[allow].
- Naming per RFC 430; as_/to_/into_ conversion prefixes; Debug on public
  types; doc comments on public items that carry invariants.

## Async and Axum

- Never block Tokio workers: Argon2, sync SQLite, CPU loops, std::fs do not
  belong in handlers. Blocking work goes to spawn_blocking or a dedicated
  thread, concurrency-bounded (semaphore or single worker); unbounded
  blocking queues are a finding. Rule of thumb: under 10-100us between awaits.
- Never hold std::sync::MutexGuard across .await; scope guards in blocks.
  Check for lock-ordering and re-entrant lock deadlocks (a method holding
  the DB mutex calling another that locks it).
- Every outbound call has a timeout; every queue/channel is bounded or the
  bound is justified; background tasks are awaited, aborted, or owned.
- Graceful shutdown, request body limits, and concurrency limits at
  boundaries (fetch, hashing, upstream APIs) are explicit.

## SQLite and data

- WAL on, busy_timeout set, one writer, pooled readers sized to target CPU
  (4 readers saturate 1.5 vCPU; re-measure for 1/8 OCPU, consider 2).
- Migrations append-only, tested against legacy/artificial old databases;
  guards for tables that may not exist yet.
- Queries: window/limit pushed into SQL, not filtered in Rust; indexes match
  ORDER BY; LIKE patterns escaped; user input never concatenated into SQL
  (rule patterns included); N+1 and per-row subqueries named.
- Retention, dedupe, and rules behavior verified at the API level, per-user
  isolation tested (another user's row is 404, not 403 or data).

## Security surface

- SSRF: fetch targets validated, private/loopback blocked by default,
  redirects re-validated, response bodies streamed with a byte cap,
  content types not trusted.
- Auth: Argon2 params at OWASP floor or above, dummy-hash timing path,
  session and API tokens stored hashed only, constant-time where compared,
  token-in-URL exposure named as a tradeoff, rotation invalidates.
- Headers: CSP (inline allowances justified), nosniff, frame denial,
  referrer policy; cookies HttpOnly/SameSite/Secure posture stated.
- Frontend: no {@html} on feed content, hrefs scheme-checked twice (API and
  UI), discussion/thumbnail URLs treated as untrusted.
- Supply chain: Cargo.lock committed, builds --locked in CI, cargo audit /
  cargo deny in CI, new deps justified (size, unsafe, build scripts,
  proc macros run at build time), cargo tree --duplicates checked.

## Performance and RAM

- Allocator retention is a first-class metric: RSS after load, not just
  peak during. Per-thread arenas (Argon2) and pool sizes are findings.
- Clone audit on hot paths: clones that exist only to satisfy the borrow
  checker; allocation in feed/digest/cluster paths; embedding cost per item.
- Binary size and cold start tracked; release profile choices justified
  (opt-level, lto, strip, panic strategy) against the RAM/startup budget.

## Tests

- Integration tests through the public API for auth, isolation, fetch,
  reading state, rules, tokens; unit tests for parsers, canonicalization,
  embeddings, migrations.
- Fuzz or property-test parsers of untrusted input (RSS/Atom/OPML/JSON
  connectors); malformed input must error, never panic or hang.
- A test that only asserts status 200 without body/state is weak; name it.
- Red-first evidence for new behavior; regression test for every bug fixed.

## Report shape

Concrete examples first, then issues. Findings ordered by severity with
file:line, measured numbers where claimed, top 5 fixes with effort, and an
explicit "what is genuinely good" section. Say what was not checked.

## Agentic development workflow

The same rules govern writing code here, not only auditing it.

- Slice discipline: one vertical slice at a time on its own branch stacked
  on the previous slice. Tests first: write the failing integration or
  component test, watch it fail for the right reason, then implement.
  Commit per logical sub-slice plus a docs commit; never commit on a red
  suite, and re-run the specific failing test before amending.
- Before coding: read the module you will touch and its tests; check
  whether the feature already exists in another form. Validate necessity
  and existing solutions before adding a dependency, table, or endpoint.
- Schema changes: append a numbered migration, never edit an applied one;
  add legacy guards when old databases may lack the table; update the
  user_version expectations in tests.
- API changes: DTO first, regenerate frontend types
  (`cd frontend && bun run gen:api`), update component fixtures for new
  fields, keep OpenAPI honest (required nullable fields marked).
- Frontend changes: component test before implementation, format, check,
  test. No {@html} on feed content; keyboard handlers ignore form fields.
- Concurrency changes: state which thread/pool runs the work, what bounds
  it, and what it does to RSS; benchmark before and after with bench.py
  when the change touches hashing, fetching, queries, or ranking.
- Done means: make check green with exact counts reported, README updated
  for new env vars/routes, bench rerun if performance-relevant, branch and
  commit hashes named, push state stated honestly (local vs pushed),
  e2e run or explicitly not run.
- Stop conditions: Nic's scope and stop mean stop. An informational
  question is not a build request. Defaults chosen without his explicit
  approval (scheduled fetch on, retention 90 days) are flagged as such.
