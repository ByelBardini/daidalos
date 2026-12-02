# Imagem do daidalos-server. Build da raiz do repositório:
#   docker build -f server/Dockerfile -t daidalos-server .

FROM rust:1.99-bookworm AS build
WORKDIR /src
COPY . .
# Os caches do registro e do target aceleram o rebuild; o binário sai do cache por cp.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p daidalos-server \
    && cp target/release/daidalos-server /usr/local/bin/daidalos-server

FROM debian:bookworm-slim
# ca-certificates para o TLS do Postgres e do S3; curl para o healthcheck do compose.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --no-create-home daidalos
COPY --from=build /usr/local/bin/daidalos-server /usr/local/bin/daidalos-server
USER daidalos
ENV DAIDALOS_BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/daidalos-server"]
