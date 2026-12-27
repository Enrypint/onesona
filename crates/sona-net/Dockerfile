# Build from the repository root: docker build -f crates/sona-net/Dockerfile -t sona-relay .
FROM rust:1.99-slim-bookworm AS build
WORKDIR /sona
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY games games
RUN cargo build --release --locked -p sona-net --features server && mkdir /relay /secret

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /sona/target/release/sona-relay /
COPY --from=build --chown=nonroot:nonroot /relay /relay
COPY --from=build --chown=nonroot:nonroot /secret /secret
VOLUME /relay /secret
EXPOSE 7660
# The relay keeps nothing that a sudden end could damage.
STOPSIGNAL SIGKILL
ENTRYPOINT ["/sona-relay", "--listen", "0.0.0.0:7660", "--folder", "/relay", "--secret", "/secret/ids"]
