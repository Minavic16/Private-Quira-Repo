SHELL := /bin/sh

# The current development host has limited disk and memory. Override on a normal
# machine, for example: make CARGO_BUILD_JOBS=4 api-test
CARGO_BUILD_JOBS ?= 1

.PHONY: help verify verify-all \
	api-run api-migrate api-fmt api-fmt-check api-check api-clippy api-test api-verify \
	web-install web-dev web-typecheck web-test web-build web-verify-ui \
	mobile-get mobile-analyze mobile-test mobile-format-check \
	db-up db-down db-logs check-openapi

help:
	@echo "Quira development targets"
	@echo ""
	@echo "  make verify              Rust checks + prototype checks + contract JSON"
	@echo "  make verify-all          verify + Flutter checks (requires Flutter)"
	@echo ""
	@echo "  make api-run             Run the API (no database required for liveness)"
	@echo "  make api-migrate         Apply PostgreSQL migrations (DATABASE_URL required)"
	@echo "  make api-verify          Format check, check, clippy and tests"
	@echo ""
	@echo "  make db-up               Start local PostgreSQL with Docker/Podman"
	@echo "  make db-down             Stop local PostgreSQL"
	@echo ""
	@echo "  make web-dev             Run the React prototype"
	@echo "  make web-verify-ui       Playwright journey (requires preview on :4173)"
	@echo ""
	@echo "  make mobile-analyze      Flutter analyze (requires Flutter)"
	@echo "  make mobile-test         Flutter tests (requires Flutter)"

verify: api-verify web-typecheck web-test web-build check-openapi

verify-all: verify mobile-analyze mobile-test mobile-format-check

api-run:
	cd services/api && CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo run

api-migrate:
	cd services/api && CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo run --bin migrate

api-fmt:
	cd services/api && cargo fmt --all

api-fmt-check:
	cd services/api && cargo fmt --all -- --check

api-check:
	cd services/api && CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo check --all-targets

api-clippy:
	cd services/api && CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo clippy --all-targets -- -D warnings

api-test:
	cd services/api && CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo test

api-verify: api-fmt-check api-check api-clippy api-test

web-install:
	cd apps/web-prototype && npm install

web-dev:
	cd apps/web-prototype && npm run dev

web-typecheck:
	cd apps/web-prototype && npm run typecheck

web-test:
	cd apps/web-prototype && npm test

web-build:
	cd apps/web-prototype && npm run build

web-verify-ui:
	cd apps/web-prototype && npm run verify:ui

mobile-get:
	cd apps/mobile && flutter pub get

mobile-analyze:
	cd apps/mobile && flutter analyze

mobile-test:
	cd apps/mobile && flutter test

mobile-format-check:
	cd apps/mobile && dart format --output=none --set-exit-if-changed lib test

db-up:
	docker compose -f infra/compose.yaml up -d postgres

db-down:
	docker compose -f infra/compose.yaml down

db-logs:
	docker compose -f infra/compose.yaml logs -f postgres

check-openapi:
	python3 -m json.tool contracts/openapi/quira.v1.json > /dev/null
	@echo "OpenAPI JSON is valid JSON"
