.PHONY: up migrate migrate-test shell test frontend-dev frontend-build

up:
    docker-compose up --build

migrate:
    docker-compose run --rm app bash -lc "sqlx migrate run --source backend/migrations --database $$DATABASE_URL"

migrate-test:
    docker-compose run --rm app bash -lc "DATABASE_URL=$$DATABASE_URL_TEST sqlx migrate run --source backend/migrations"

shell:
    docker-compose run --rm app bash

test:
    cd backend && cargo test -- --nocapture

frontend-dev:
    docker-compose up --build frontend

frontend-build:
    cd frontend && pnpm install --frozen-lockfile || npm install && pnpm run build || npm run build
