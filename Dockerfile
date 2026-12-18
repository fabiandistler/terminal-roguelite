FROM rust:1-bookworm AS build
WORKDIR /app
RUN rustup target add wasm32-unknown-unknown
COPY . .
RUN cargo test --locked && cargo build --release --locked

FROM debian:bookworm-slim
COPY --from=build /app/target/release/hollow-crown /usr/local/bin/hollow-crown
ENV HOST=0.0.0.0
EXPOSE 8000
USER 65534
ENTRYPOINT ["/usr/local/bin/hollow-crown"]
