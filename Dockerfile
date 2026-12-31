# syntax=docker/dockerfile:1

# ---- Web interface (the same files for every platform) ----------------------
FROM --platform=$BUILDPLATFORM node:26-trixie-slim AS frontend
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

# ---- Server, with the web interface embedded in the binary ------------------
FROM rust:1-slim-trixie AS backend
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY backend/Cargo.toml backend/
# Compile the dependencies alone first: this layer stays cached until
# Cargo.toml or Cargo.lock change.
RUN mkdir backend/src \
    && echo 'fn main() {}' > backend/src/main.rs \
    && touch backend/src/lib.rs \
    && cargo build --release --locked \
    && rm -rf backend/src
COPY backend/ backend/
COPY --from=frontend /src/frontend/dist frontend/dist
RUN touch backend/src/main.rs backend/src/lib.rs \
    && cargo build --release --locked \
    && install -D target/release/libr3d /out/usr/local/bin/libr3d \
    && mkdir -p /out/library

# ---- Runtime: glibc, CA certificates and a non-root user, nothing else ------
FROM gcr.io/distroless/cc-debian13:nonroot
LABEL org.opencontainers.image.title="libr3d" \
      org.opencontainers.image.description="Self-hosted library for 3D printing projects, with an MCP server" \
      org.opencontainers.image.licenses="MIT"
COPY --from=backend /out/usr/local/bin/libr3d /usr/local/bin/libr3d
COPY --from=backend --chown=65532:65532 /out/library /library
ENV LIBR3D_LIBRARY=/library \
    LIBR3D_BIND=0.0.0.0:8080 \
    LIBR3D_ALLOWED_HOSTS=*
VOLUME /library
EXPOSE 8080
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/libr3d"]
CMD ["serve"]
