# Stage 1: Build React SPA
FROM docker.io/library/node:24-alpine AS web-builder
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

# Stage 2: Build Rust Axum Server
FROM docker.io/library/rust:1-bookworm AS rust-builder
WORKDIR /app/backend
COPY backend/Cargo.toml backend/Cargo.lock* ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && cargo build --release || true
COPY backend/ ./
RUN cargo build --release

# Stage 3: Minimal Runtime
FROM docker.io/library/debian:bookworm-slim
RUN useradd -u 1000 -m -s /sbin/nologin notecraft && mkdir -p /data && chown 1000:1000 /data
WORKDIR /app
COPY --from=rust-builder /app/backend/target/release/notecraft-server /app/notecraft-server
COPY --from=web-builder /app/web/dist /app/web/dist
USER 1000:1000
ENV BIND_ADDR=0.0.0.0:8150
ENV DATABASE_URL=sqlite:///data/notecraft.db?mode=rwc
ENV ATTACHMENTS_DIR=/data/attachments
ENV STATIC_DIR=/app/web/dist
EXPOSE 8150
CMD ["/app/notecraft-server"]
