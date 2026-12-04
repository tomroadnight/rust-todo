# build stage
FROM rust:1.94 AS build
WORKDIR /app

RUN apt-get update && \
    apt-get install -y pkg-config libssl-dev build-essential ca-certificates && \
    rm -rf /var/lib/apt/lists/*

COPY Cargo.toml ./
COPY Cargo.lock ./
COPY src ./src
COPY migrations ./migrations

RUN cargo build --release --locked

# runtime stage
FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

RUN groupadd --system --gid 10001 app && \
    useradd --system --uid 10001 --gid app --no-create-home --shell /usr/sbin/nologin app
COPY --from=build --chown=app:app /app/target/release/my-rust-todo /usr/local/bin/my-rust-todo

USER app
EXPOSE 8080
CMD ["/usr/local/bin/my-rust-todo"]