# syntax=docker/dockerfile:1

FROM node:24-trixie-slim AS frontend
WORKDIR /app
COPY package.json package-lock.json .npmrc ./
RUN npm ci --no-audit --no-fund
COPY . .
RUN npm run build

# The official Rust image, with cargo-chef.
FROM lukemathwalker/cargo-chef:latest-rust-1-trixie AS rust
WORKDIR /app

# List the dependencies. The list stays the same until they change, whatever else does.
FROM rust AS dependencies
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Compile them in a layer of their own, because they take most of the time.
FROM rust AS backend
COPY --from=dependencies /app/recipe.json .
RUN cargo chef cook --release --locked --recipe-path recipe.json
COPY . .
RUN cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 1000 --home-dir /app ferropaper
WORKDIR /app
COPY --from=backend /app/target/release/ferropaper /usr/local/bin/ferropaper
COPY --from=frontend /app/public ./public
COPY resources/views ./resources/views
COPY plugins ./plugins
COPY --chown=ferropaper storage ./storage
COPY docker/entrypoint.sh /usr/local/bin/entrypoint
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0 SERVER_PORT=8000
USER ferropaper
VOLUME /app/storage
EXPOSE 8000
ENTRYPOINT ["entrypoint"]
