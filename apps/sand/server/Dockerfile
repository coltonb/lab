# Build from the repo root, where the lock file is:
#   docker build -f apps/sand/server/Dockerfile .
# rustup installs the toolchain in rust-toolchain.toml on the first cargo command.
FROM rust:1.100.0-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
RUN apk add --no-cache musl-dev
WORKDIR /repo
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
# Cargo reads every member's manifest.
COPY apps/sand apps/sand
COPY tools/wasm-bindgen tools/wasm-bindgen
RUN cargo build --locked --release --package sand-server

# The binary is statically linked, so needs nothing else.
FROM scratch
COPY --from=build /repo/target/release/sand-server /sand-server
USER 65532:65532
HEALTHCHECK --interval=10s --timeout=5s --retries=3 CMD ["/sand-server", "check"]
CMD ["/sand-server"]
