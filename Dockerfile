FROM rust:1-slim AS build
WORKDIR /build
COPY engine/ .
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=build /build/target/release/noti-engine /usr/local/bin/noti-engine
WORKDIR /app
CMD ["noti-engine"]
