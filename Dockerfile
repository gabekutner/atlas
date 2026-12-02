FROM rust:1-slim-bookworm AS build

WORKDIR /src
COPY . .

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p atlas-server -p atlas-builder -p atlas-upload \
    && mkdir /out \
    && cp target/release/atlas-server target/release/atlas-builder target/release/atlas-upload /out/

FROM debian:bookworm-slim

RUN useradd --system atlas && mkdir /cache && chown atlas /cache

COPY --from=build /out/ /usr/local/bin/

USER atlas
ENV ATLAS_CACHE=/cache
EXPOSE 50051 8080

CMD ["atlas-server"]
