# syntax=docker/dockerfile:1

FROM node:24-trixie-slim AS frontend
WORKDIR /app
COPY package.json package-lock.json .npmrc ./
RUN npm ci --no-audit --no-fund
COPY . .
RUN npm run build

FROM rust:1-trixie AS backend
WORKDIR /app
COPY . .
# The cache mounts are not part of the image, so copy the binary out of them.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked && cp target/release/ferropaper /usr/local/bin/ferropaper

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 1000 --home-dir /app ferropaper
WORKDIR /app
COPY --from=backend /usr/local/bin/ferropaper /usr/local/bin/ferropaper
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
