FROM node:24-bookworm-slim AS web
WORKDIR /www
COPY admin/package*.json ./
RUN npm ci
COPY admin/ .
COPY crates/tero-ai/providers.json /crates/tero-ai/providers.json
COPY assets/icons/ /assets/icons/
COPY assets/illustrations/rings.svg /assets/illustrations/rings.svg
RUN npm run build
FROM rust:bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY recipes/ recipes/
ARG TERO_BUILD_JOBS
RUN CARGO_BUILD_JOBS=${TERO_BUILD_JOBS:-2} cargo build --locked --release -p tero-server --features organization
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends libssl3 ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /opt/tero
COPY --from=web /www/dist admin/dist/
COPY --from=build /src/target/release/tero-server /usr/local/bin/
USER 65532:65532
ENV TERO_LISTEN=0.0.0.0:8940
EXPOSE 8940
ENTRYPOINT ["tero-server"]
