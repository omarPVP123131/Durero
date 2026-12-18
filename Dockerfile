# Durero ECO-05: amd64 build inputs pinned by immutable manifest digests.
FROM rust:1.85.1-bookworm@sha256:bf7d87666c4da6eace19e06d21bc4859c6e2a5c97a21ac273b0e082112753cf0 AS build

# Avoid rustup resolving rust-toolchain.toml over the network; the base image
# already contains this exact compiler, and build dependencies are all paths.
ENV RUSTUP_TOOLCHAIN=1.85.1 CARGO_NET_OFFLINE=true
WORKDIR /workspace
COPY Durero/ /workspace/Durero/
COPY abada-src/ /workspace/abada-src/
WORKDIR /workspace/Durero

RUN cargo build --release --locked --offline -p durero-cli
# The final image is emitted only if an actual starter project verifies.
RUN ./target/release/durero check plantillas/informe/main.dur

FROM debian:bookworm-slim@sha256:311f7a192fd9a92b165a86b32fa3aae9005b11849bfb1db2d4fd784559ee464f AS runtime
COPY --from=build /workspace/Durero/target/release/durero /usr/local/bin/durero
WORKDIR /work
USER 65532:65532
ENTRYPOINT ["durero"]
CMD ["--version"]
