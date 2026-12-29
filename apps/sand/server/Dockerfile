# Build from the repo root, where the lock file is:
#   docker build -f apps/sand/server/Dockerfile .
# What an earlier build compiled, to start from. Empty unless a build names it
# with --build-context cache=<directory>.
FROM scratch AS cache

# rustup installs the toolchain in rust-toolchain.toml on the first cargo command.
FROM rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache musl-dev
WORKDIR /repo
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
# Cargo reads every member's manifest.
COPY apps/sand apps/sand
# Cargo keeps what it compiled of the crates that Cargo.lock pins. Ours are newer
# than it, so are compiled again.
COPY --from=cache / target/
# Both commands name both packages, or Cargo picks the dependencies' features
# apart and compiles them twice.
RUN cargo build --locked --release --package sand-server --package sand-core
# The pages have to move rigid bodies just as this machine does. This is the only
# build on ARM, so check that here.
RUN cargo test --locked --release --quiet --package sand-server --package sand-core --test determinism
# For a volume to take its owner from.
RUN mkdir /data

# For the next build's cache: --target compiled --output <directory>.
FROM scratch AS compiled
COPY --from=build /repo/target /

# The binary is statically linked, so needs nothing else.
FROM scratch
COPY --from=build /repo/target/release/sand-server /sand-server
COPY --from=build --chown=65532:65532 /data /data
USER 65532:65532
# It listens only once a new world has settled, which is slow.
HEALTHCHECK --interval=10s --timeout=5s --retries=3 --start-period=150s --start-interval=5s CMD ["/sand-server", "check"]
CMD ["/sand-server"]
