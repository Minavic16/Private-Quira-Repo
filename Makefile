SHELL := /bin/sh

# The current development host has limited disk and memory. Override on a normal
# machine, for example: make CARGO_BUILD_JOBS=4 api-test
CARGO_BUILD_JOBS ?= 1

.PHONY: help verify verify-all \
	api-run api-migrate api-fmt api-fmt-check api-check api-clippy api-test api-test-db api-verify \
	web-install web-dev web-typecheck web-test web-build web-verify-ui \
	ui-install ui-test \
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
	@echo "  make api-test-db         Run all gated PostgreSQL contract tests"
	@echo ""
	@echo "  make db-up               Start local PostgreSQL with Docker/Podman"
	@echo "  make db-down             Stop local PostgreSQL"
	@echo ""
	@echo "  make web-dev             Run the React prototype"
	@echo "  make web-verify-ui       Playwright journey (requires preview on :4173)"
	@echo "  make ui-test             Static UI prototype tests (requires Node)"
	@echo ""
	@echo "  make mobile-analyze      Flutter analyze (requires Flutter)"
	@echo "  make mobile-test         Flutter tests (requires Flutter)"

verify: api-verify web-typecheck web-test web-build ui-test check-openapi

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
	cd services/api && CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo test --locked

api-test-db:
	@test -n "$$TEST_DATABASE_URL" || { \
		echo "TEST_DATABASE_URL must point at a disposable PostgreSQL database"; \
		exit 1; \
	}
	cd services/api && QUIRA_REQUIRE_DATABASE_TESTS=1 \
		CARGO_BUILD_JOBS=$(CARGO_BUILD_JOBS) cargo test --locked \
		--test postgres_contract --test content_postgres \
		--test auth_postgres --test learning_postgres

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

ui-install:
	cd apps/ui-prototype && npm ci

ui-test:
	cd apps/ui-prototype && npm test

mobile-get:
	cd apps/mobile && flutter pub get --enforce-lockfile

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
