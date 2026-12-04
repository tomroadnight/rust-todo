# Garage GT Todo

A Docker-first full-stack todo application for managing garage and vehicle maintenance tasks.

The backend is written in Rust with Axum and SQLx. PostgreSQL stores users and todos, Redis provides todo caching, and the frontend uses React, TypeScript, Vite, and Material UI.

## Stack

- **Frontend:** React 18, TypeScript, Vite, Material UI, Axios
- **Backend:** Rust, Axum, SQLx, Argon2, JSON Web Tokens
- **Data:** PostgreSQL 15
- **Cache:** Redis 7.4
- **Development:** Docker Compose and VS Code Dev Containers

## Services

| Service | Address | Purpose |
| --- | --- | --- |
| Frontend | http://localhost:5173 | React development server |
| Backend API | http://localhost:8080 | Authentication and todo endpoints |
| PostgreSQL | localhost:5432 | Persistent application data |
| Redis | localhost:6379 | Per-user todo cache |

## Quick Start

Create the ignored root `.env` file from the example before opening the Dev Container, then set `JWT_SECRET` to a random value of at least 32 characters:

```bash
cp .env.example .env
```

Install Docker Desktop and the VS Code Dev Containers extension, then open the repository in VS Code and run **Dev Containers: Reopen in Container** from the Command Palette. The container starts PostgreSQL, Redis, and the frontend, and mounts the repository so edits are available immediately.

To run and debug the Rust API, set a breakpoint and press **F5**, then choose **Debug Rust API**. VS Code builds the backend and launches it under CodeLLDB inside the dev container. SQLx migrations run automatically when the API starts. Open http://localhost:5173 for the frontend or http://localhost:8080 for the API.

Alternatively, start the services from a terminal at the repository root:

```bash
docker compose -f .devcontainer/docker-compose.yml up --build -d
```

Then run the backend in the development container:

```bash
docker compose -f .devcontainer/docker-compose.yml exec app cargo run
```

The backend waits for PostgreSQL, then runs SQLx migrations embedded from `backend/migrations` before starting the API. No manual migration step is required for Docker development.

Check service status:

```bash
docker compose -f .devcontainer/docker-compose.yml ps
```

View logs:

```bash
docker compose -f .devcontainer/docker-compose.yml logs --tail=200 app
```

Stop the stack:

```bash
docker compose -f .devcontainer/docker-compose.yml down
```

Reset containers and local database data:

```bash
docker compose -f .devcontainer/docker-compose.yml down -v
```

## Authentication

The API uses bearer JWT authentication.

1. Register or log in through the frontend.
2. The backend returns a JWT.
3. Protected requests send:

```text
Authorization: Bearer <token>
```

Passwords must be 12 to 1024 bytes and are hashed with Argon2. Access tokens expire after 60 minutes by default; set `JWT_TTL_MINUTES` to a value between 1 and 1440 to change that. `POST /api/auth/logout` revokes the current token in Redis until it expires. Protected requests fail with `503` if Redis is unavailable, rather than bypassing revocation checks. Tokens issued before this release do not contain token IDs and require a one-time sign-in again.

To rotate the signing secret without immediately invalidating active tokens, provide the new value as `JWT_SECRET` and the old value as `JWT_PREVIOUS_SECRET` (or use the corresponding `_FILE` variables for mounted secret files). Newly issued tokens use the current secret; tokens signed with the previous secret remain valid until expiry. Remove the previous key after the maximum old-token lifetime.

## API

### Authentication

```text
POST /api/auth/register
POST /api/auth/login
POST /api/auth/logout
```

Example registration:

```bash
curl -X POST http://localhost:8080/api/auth/register \
  -H 'Content-Type: application/json' \
  -d '{"email":"driver@example.com","password":"replace-with-a-strong-password"}'
```

### Todos

```text
GET    /api/todos
POST   /api/todos
PUT    /api/todos/{id}/toggle
```

Example create request:

```bash
curl -X POST http://localhost:8080/api/todos \
  -H 'Content-Type: application/json' \
  -H 'Authorization: Bearer <token>' \
  -d '{"title":"Change engine oil"}'
```

Todo records are isolated by authenticated user ID.

## Configuration

Docker Compose provides development defaults:

| Variable | Development value | Purpose |
| --- | --- | --- |
| `DATABASE_URL` | `postgres://postgres:postgres@db:5432/todos` | PostgreSQL connection |
| `REDIS_URL` | `redis://redis:6379` | Redis connection |
| `JWT_SECRET` | Set in the ignored root `.env` file | JWT signing secret |

For deployments beyond localhost, provide `JWT_SECRET`, `DATABASE_URL`, and `REDIS_URL` through your deployment environment or secret manager. The corresponding `_FILE` variables allow mounting secrets from files. Do not commit credentials; `.env` and the `secrets/` directory are ignored by Git.

## Database

SQLx migrations live in `backend/migrations`.

A Docker startup runs the embedded migrations automatically through SQLx. For manual migration work:

```bash
cd backend
sqlx migrate run --database-url 'postgres://postgres:postgres@localhost:5432/todos'
```

## Testing

Backend tests:

```bash
cd backend
cargo test
```

Run frontend checks through Docker:

```bash
docker compose -f .devcontainer/docker-compose.yml exec frontend pnpm run build
```

## Security Notes

This repository uses Argon2 password hashing, bearer JWT authentication, SQL parameter binding, user-scoped Redis cache keys, Redis-backed JWT revocation, per-IP rate limits, explicit CORS, and security headers. The checked-in Compose setup is for localhost development; deployments beyond localhost require separately configured TLS, protected service networking, and secret management.

Before a real deployment, configure and test database backups/restores, monitor logs and service health, and scan images/dependencies. The built-in rate limiter is process-local; use shared storage before running multiple API replicas.

## Repository Layout

```text
backend/
  migrations/       SQLx database migrations
  src/              Rust API, auth, database, and handlers
  Dockerfile        Backend build and runtime image
frontend/
  src/api/          Axios API clients
  src/auth/         Browser token storage
  src/components/   Reusable React components
  src/pages/        Application pages
  Dockerfile        Frontend development image
.devcontainer/      Docker Compose development environment
