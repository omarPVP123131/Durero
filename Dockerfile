# Durero ECO-05: build inputs are pinned and the context supplies the verified checker.
FROM rust:1.85.1-bookworm@sha256:bf7d87666c4da6eace19e06d21bc4859c6e2a5c97a21ac273b0e082112753cf0 AS build

ENV RUSTUP_TOOLCHAIN=1.85.1 CARGO_NET_OFFLINE=true
WORKDIR /workspace
COPY Durero/ /workspace/Durero/
COPY abada/abada_checker /usr/local/bin/abada_checker
COPY abada/abada-release.json /usr/share/doc/durero/abada-release.json
ENV DURERO_ABADA_BIN=/usr/local/bin/abada_checker
WORKDIR /workspace/Durero

RUN cargo build --release --locked --offline -p durero-cli
RUN ./target/release/durero check templates/report/main.dur

FROM debian:bookworm-slim@sha256:311f7a192fd9a92b165a86b32fa3aae9005b11849bfb1db2d4fd784559ee464f AS runtime
COPY --from=build /workspace/Durero/target/release/durero /usr/local/bin/durero
COPY --from=build /usr/local/bin/abada_checker /usr/local/bin/abada_checker
COPY --from=build /usr/share/doc/durero/abada-release.json /usr/share/doc/durero/abada-release.json
WORKDIR /work
USER 65532:65532
ENTRYPOINT ["durero"]
CMD ["--version"]
