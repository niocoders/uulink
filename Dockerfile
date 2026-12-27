FROM node:22-alpine AS ui-builder
WORKDIR /src/web-ui
COPY web-ui/package.json web-ui/package-lock.json ./
RUN npm ci
COPY web-ui/ ./
RUN npm run build

FROM rust:1.101-bookworm AS server-builder
WORKDIR /src
COPY --from=ui-builder /src/web-ui/dist ./web-ui/dist
COPY server/ ./server/
WORKDIR /src/server
RUN cargo build --locked --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=server-builder /src/server/target/release/uulink-server /usr/local/bin/uulink-server
ENV UULINK_BIND=0.0.0.0:9527
ENV UULINK_CONFIG=/app/data/config.toml
VOLUME ["/app/data"]
EXPOSE 9527
CMD ["uulink-server"]
