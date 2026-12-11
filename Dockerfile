# syntax=docker/dockerfile:1

# Marquee Self-Hosted container image.
# Multi-stage: build the Svelte frontend, build the headless Rust server,
# then keep only the runtime pieces in a slim Linux image.
# No secret value, credential, token or personal server address belongs here.

# Stage 1: frontend build.
FROM node:22-bookworm-slim AS frontend
WORKDIR /build
RUN corepack enable
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY index.html svelte.config.js tsconfig.json vite.config.ts VERSION ./
COPY public ./public
COPY src ./src
RUN pnpm build

# Stage 2: headless server build.
FROM rust:1-bookworm AS server
WORKDIR /build
COPY src-tauri/Cargo.toml src-tauri/Cargo.lock ./src-tauri/
COPY src-tauri/src ./src-tauri/src
COPY src-tauri/migrations ./src-tauri/migrations
COPY extensions ./extensions
RUN cargo build --release --locked --manifest-path src-tauri/Cargo.toml

# Stage 3: runtime.
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates ffmpeg mpv \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 marquee \
    && useradd --system --uid 10001 --gid marquee --home-dir /app --no-create-home marquee
WORKDIR /app
COPY --from=frontend /build/dist ./dist
COPY --from=server /build/src-tauri/target/release/marquee-self-hosted-server /usr/local/bin/marquee-self-hosted-server
RUN mkdir -p /data && chown marquee:marquee /data
USER marquee
# The server listens on all interfaces inside the container so the front
# proxy on the same private network can reach it. The port is never
# published to the host; see compose.example.yaml.
ENV MARQUEE_BIND_ADDR=0.0.0.0:8787 \
    MARQUEE_DATA_DIR=/data \
    MARQUEE_DIST_DIR=/app/dist
VOLUME ["/data"]
ENTRYPOINT ["marquee-self-hosted-server"]
