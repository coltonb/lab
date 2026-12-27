# Build from the repo root, where the lock file is:
#   docker build -f apps/sand/server/Dockerfile .
# rustup installs the toolchain in rust-toolchain.toml on the first cargo command.
FROM rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache musl-dev
WORKDIR /repo
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
# Cargo reads every member's manifest.
COPY apps/sand apps/sand
COPY tools/wasm-bindgen tools/wasm-bindgen
RUN cargo build --locked --release --package sand-server
# For a volume to take its owner from.
RUN mkdir /data

# The binary is statically linked, so needs nothing else.
FROM scratch
COPY --from=build /repo/target/release/sand-server /sand-server
COPY --from=build --chown=65532:65532 /data /data
USER 65532:65532
HEALTHCHECK --interval=10s --timeout=5s --retries=3 CMD ["/sand-server", "check"]
CMD ["/sand-server"]
