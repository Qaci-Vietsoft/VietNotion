# Ảnh chạy máy chủ VietNotion trên cloud (Fly.io). Giao diện web phục vụ riêng ở Cloudflare
# Pages; thư mục static/ vẫn được chép vào để mở thẳng địa chỉ máy chủ cũng dùng được.
FROM rust:1.100-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release --locked --bin server --bin migrate

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 vietnotion
COPY --from=build /app/target/release/server /usr/local/bin/vietnotion-server
COPY --from=build /app/target/release/migrate /usr/local/bin/vietnotion-migrate
# STATIC_DIR được ghi cứng lúc biên dịch theo đường dẫn crate trong bước build.
COPY --from=build /app/crates/server/static /app/crates/server/static
USER vietnotion
ENV LISTEN_ADDR=0.0.0.0:8080
EXPOSE 8080
# Chạy di trú trước khi nhận yêu cầu; di trú hỏng thì máy không lên, không phục vụ lược đồ cũ.
CMD ["sh", "-c", "vietnotion-migrate up && exec vietnotion-server"]
