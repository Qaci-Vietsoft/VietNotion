# Ảnh chạy máy chủ VietNotion trên cloud (Azure Container Apps). Giao diện web phục vụ riêng ở
# Cloudflare Pages; thư mục static/ vẫn được chép vào để mở thẳng địa chỉ máy chủ cũng dùng được.
#
# Bước biên dịch chạy ở kiến trúc của máy dựng và biên dịch chéo sang kiến trúc đích, nên dựng
# ảnh linux/amd64 trên Mac ARM không phải giả lập cả trình biên dịch Rust:
#   docker buildx build --platform linux/amd64 -t <ảnh> .
FROM --platform=$BUILDPLATFORM rust:1.100-bookworm AS build
ARG TARGETARCH
WORKDIR /app
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) triple=x86_64-unknown-linux-gnu; gcc=x86-64-linux-gnu ;; \
      arm64) triple=aarch64-unknown-linux-gnu; gcc=aarch64-linux-gnu ;; \
      *) echo "kiến trúc chưa hỗ trợ: $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    echo "$triple" > /target; \
    if [ "$(rustc -vV | sed -n 's/^host: //p')" != "$triple" ]; then \
      apt-get update && apt-get install -y --no-install-recommends "gcc-$gcc" "libc6-dev-$TARGETARCH-cross"; \
      rustup target add "$triple"; \
    fi
COPY . .
RUN set -eu; triple="$(cat /target)"; \
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
           CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
           CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
           CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc; \
    if [ "$(rustc -vV | sed -n 's/^host: //p')" = "$triple" ]; then \
      unset CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER CC_x86_64_unknown_linux_gnu \
            CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER CC_aarch64_unknown_linux_gnu; \
    fi; \
    cargo build --release --locked --target "$triple" --bin server --bin migrate; \
    mkdir -p /out && cp "target/$triple/release/server" "target/$triple/release/migrate" /out/

FROM debian:bookworm-slim
# PlantUML chạy ở tiến trình riêng (xem crates/server/src/pages/plantuml.rs). Dùng bản chính thức
# cố định phiên bản và mã băm, KHÔNG dùng gói `plantuml` của Debian: nó là bản 2020 chưa có chế độ
# bảo mật, nên `!include /etc/passwd` đọc được tệp trên máy chủ. Bản GPL của PlantUML chạy như
# một lệnh ngoài do quản trị đặt, không được liên kết vào máy chủ.
ADD --checksum=sha256:26518e14a3a04100cd76c0d96cab2d1171f36152215edd9790a28d20268200c1 \
    https://github.com/plantuml/plantuml/releases/download/v1.2025.4/plantuml-1.2025.4.jar /opt/plantuml.jar
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates default-jre-headless graphviz fonts-dejavu-core \
 && rm -rf /var/lib/apt/lists/* \
 && chmod 0644 /opt/plantuml.jar \
 && useradd --system --uid 10001 vietnotion
COPY --from=build /out/server /usr/local/bin/vietnotion-server
COPY --from=build /out/migrate /usr/local/bin/vietnotion-migrate
# STATIC_DIR được ghi cứng lúc biên dịch theo đường dẫn crate trong bước build.
COPY --from=build /app/crates/server/static /app/crates/server/static
USER vietnotion
ENV LISTEN_ADDR=0.0.0.0:8080 \
    VIETNOTION_PLANTUML_CMD="java -jar /opt/plantuml.jar -tsvg -pipe" \
    VIETNOTION_PLANTUML_TIMEOUT_MS=20000 \
    PLANTUML_SECURITY_PROFILE=SANDBOX \
    JAVA_TOOL_OPTIONS="-Xmx256m -Djava.awt.headless=true"
EXPOSE 8080
# Chạy di trú trước khi nhận yêu cầu; di trú hỏng thì máy không lên, không phục vụ lược đồ cũ.
CMD ["sh", "-c", "vietnotion-migrate up && exec vietnotion-server"]
