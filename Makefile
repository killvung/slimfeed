# One gate for local work and CI. `make check` runs everything CI runs.
.PHONY: check fmt clippy test frontend

check: fmt clippy test frontend

fmt:
	cargo fmt --check

clippy:
	cargo clippy --all-targets -- -D warnings

test:
	cargo test

frontend:
	cd frontend && bun run lint && bun run check && bun run test
