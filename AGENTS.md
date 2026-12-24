# Working in slimfeed

Read AUDIT.md before auditing, reviewing, benchmarking, or developing in
this repo. It is the checklist for all four: Rust idiom, async/Axum rules,
SQLite and migrations, security surface, RAM budget, tests, and the
agentic development workflow (slice branches, tests first, commit per
sub-slice, make check with exact counts, honest push/e2e state).

Quick facts: single Rust binary, Axum + Tokio, rusqlite with bundled
SQLite, embedded SvelteKit SPA, 32MB per-app RAM cap. `make check` is the
gate. Cargo may live at ~/.cargo/bin/cargo.
