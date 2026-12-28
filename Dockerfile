# syntax=docker/dockerfile:1
# The server. It needs no rights, and writes nowhere but in /data and /tmp.
FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=target \
    cargo build --release --locked -p lihua-cli && cp target/release/lihua /

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /lihua /usr/local/bin/
# The front page of lihua.app, which is shown only there: LIHUA_PAGES=/srv/lihua
COPY site docs/images/inbox-*.webp assets/cat*.webp assets/lihua.svg assets/icon.svg /srv/lihua/
RUN useradd --uid 10001 --no-create-home lihua && install -d -o lihua -g lihua -m 700 /data
USER lihua
ENV LIHUA_DATA_DIR=/data LIHUA_LISTEN=0.0.0.0:8420
VOLUME /data
EXPOSE 8420
HEALTHCHECK --start-period=30s --start-interval=1s CMD curl -fsS http://127.0.0.1:8420/v1
CMD ["lihua", "server", "run"]
