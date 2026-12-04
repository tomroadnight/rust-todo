# build stage
FROM node:25-bookworm AS build
WORKDIR /app
COPY package.json .npmrc vite.config.ts pnpm-lock.yaml* /app/
RUN npm i -g pnpm@latest || true
RUN --mount=type=cache,target=/root/.local/share/pnpm pnpm install --no-frozen-lockfile || (pnpm approve-builds --all && pnpm install --no-frozen-lockfile)
COPY . .
RUN pnpm run build || pnpm run build

# dev stage
FROM node:25-bookworm AS dev
WORKDIR /app
COPY package.json .npmrc vite.config.ts pnpm-lock.yaml* /app/
RUN npm i -g pnpm@latest || true
RUN --mount=type=cache,target=/root/.local/share/pnpm pnpm install --no-frozen-lockfile || (pnpm approve-builds --all && pnpm install --no-frozen-lockfile)
COPY . .
CMD ["pnpm", "run", "dev", "--", "--host", "0.0.0.0"]
