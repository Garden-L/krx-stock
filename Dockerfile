FROM rust:1.91-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release --bin krx-stock

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/krx-stock /usr/local/bin/krx-stock
ENTRYPOINT ["krx-stock"]
