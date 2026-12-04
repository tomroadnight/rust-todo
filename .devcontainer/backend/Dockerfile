FROM rust:1.94-bookworm AS build

RUN apt-get update && apt-get install -y pkg-config libssl-dev build-essential && rm -rf /var/lib/apt/lists/*

WORKDIR /build/backend
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/src ./src
COPY backend/migrations ./migrations
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /build/backend/target/release/my-rust-todo /usr/local/bin/my-rust-todo
WORKDIR /workspace
CMD ["/usr/local/bin/my-rust-todo"]