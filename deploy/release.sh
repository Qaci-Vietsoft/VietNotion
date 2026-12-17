#!/usr/bin/env bash
# Một lệnh phát hành VietNotion: dựng + đưa giao diện lên Cloudflare Pages, dựng + đẩy ảnh máy chủ
# lên GHCR, cập nhật Azure Container Apps, rồi kiểm /api/health.
#
#   deploy/release.sh [--dry-run] [--yes] [--skip-web] [--skip-server] <commit>
#
# <commit> phải là commit đang checkout (HEAD) và có tag phát hành VietNotion-vX.Y trỏ đúng vào nó.
# Cây làm việc phải sạch. --dry-run chỉ kiểm tra và in các lệnh sẽ chạy, không dựng, không đẩy gì.
# Chi tiết: deploy/README.md, mục "Phát hành bằng một lệnh".
set -euo pipefail

# ---- cấu hình (đổi bằng biến môi trường) -------------------------------------------------------
PAGES_PROJECT="${PAGES_PROJECT:-vietnotion-qaci}"
PAGES_URL="${PAGES_URL:-https://vietnotion-qaci.pages.dev}"
IMAGE_REPO="${IMAGE_REPO:-ghcr.io/tuananhpham-ad/vietnotion-server}"
AZ_RESOURCE_GROUP="${AZ_RESOURCE_GROUP:-vietnotion-rg}"
AZ_APP="${AZ_APP:-vietnotion-server}"
TAG_PATTERN="${TAG_PATTERN:-VietNotion-v[0-9]*}"
HEALTH_TRIES="${HEALTH_TRIES:-12}"      # mỗi lần cách 10 giây; máy Azure ngủ nên lần đầu chậm
WRANGLER="${WRANGLER:-npx --yes wrangler@4}"

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"

dry=0; yes=0; skip_web=0; skip_server=0; commit=""
usage() { sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'; exit "${1:-2}"; }
for a in "$@"; do
  case "$a" in
    --dry-run) dry=1 ;;
    --yes|-y) yes=1 ;;
    --skip-web) skip_web=1 ;;
    --skip-server) skip_server=1 ;;
    -h|--help) usage 0 ;;
    -*) echo "Tuỳ chọn lạ: $a" >&2; usage ;;
    *) [ -z "$commit" ] || { echo "Chỉ nhận một <commit>." >&2; usage; }; commit="$a" ;;
  esac
done
[ -n "$commit" ] || { echo "Thiếu <commit>." >&2; usage; }

die() { echo "DỪNG: $*" >&2; exit 1; }
info() { echo "==> $*"; }
# Chạy lệnh, hoặc chỉ in ra khi --dry-run. Tham số được in nguyên dạng (trừ bí mật: không đưa vào đây).
run() {
  if [ "$dry" = 1 ]; then printf '[dry-run]'; printf ' %q' "$@"; printf '\n'; else "$@"; fi
}
az() { docker run --rm -v "$HOME/.azure:/root/.azure" mcr.microsoft.com/azure-cli az "$@"; }

cd "$repo"

# ---- 1. kiểm tra an toàn ------------------------------------------------------------------------
info "Kiểm tra an toàn"
command -v git >/dev/null || die "thiếu git"
full="$(git rev-parse --verify --quiet "$commit^{commit}")" || die "không tìm thấy commit '$commit'"
head="$(git rev-parse HEAD)"
[ "$full" = "$head" ] || die "commit $commit không phải HEAD ($head). Checkout đúng tag/commit trước, vì script dựng từ cây làm việc."
[ -z "$(git status --porcelain)" ] || die "cây làm việc bẩn (có thay đổi chưa commit hoặc tệp lạ):
$(git status --short)"
tag="$(git tag --points-at "$full" --list "$TAG_PATTERN" | sort -V | tail -1)"
[ -n "$tag" ] || die "commit ${full:0:7} không có tag phát hành khớp '$TAG_PATTERN'. Gắn tag (VietNotion-vX.Y) trước khi phát hành."
short="${full:0:7}"
echo "    commit $short, tag $tag"

if git remote get-url origin >/dev/null 2>&1; then
  git fetch --quiet origin tag "$tag" 2>/dev/null || true
  if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
    remote_commit="$(git ls-remote origin "refs/tags/$tag^{}" | cut -f1)"
    [ -n "$remote_commit" ] || remote_commit="$(git ls-remote origin "refs/tags/$tag" | cut -f1)"
    [ "$remote_commit" = "$full" ] || die "tag $tag trên origin trỏ vào commit khác (${remote_commit:0:7})"
  else
    echo "    CẢNH BÁO: tag $tag chưa có trên origin" >&2
    [ "$dry" = 1 ] || die "đẩy tag lên origin trước (git push origin $tag)"
  fi
fi

missing=""
need() { command -v "$1" >/dev/null 2>&1 || missing="$missing $1"; }
[ "$skip_server" = 1 ] || { need docker; }
[ "$skip_web" = 1 ] || { need node; need npm; }
if [ -n "$missing" ]; then
  if [ "$dry" = 1 ]; then echo "    CẢNH BÁO: thiếu công cụ:$missing (thật sự chạy sẽ dừng)" >&2
  else die "thiếu công cụ:$missing"; fi
fi
if [ "$skip_web" = 0 ]; then
  [ -f "$here/pages/.env.production" ] || [ -n "${VITE_FIREBASE_API_KEY:-}" ] \
    || { [ "$dry" = 1 ] && echo "    CẢNH BÁO: thiếu deploy/pages/.env.production hoặc VITE_FIREBASE_*" >&2 \
         || die "thiếu deploy/pages/.env.production hoặc biến VITE_FIREBASE_*"; }
  if [ "$dry" = 0 ]; then
    [ -n "${CLOUDFLARE_API_TOKEN:-}" ] || echo "    (không có CLOUDFLARE_API_TOKEN: wrangler dùng phiên 'wrangler login')"
  fi
fi
if [ "$skip_server" = 0 ] && [ "$dry" = 0 ]; then
  docker info >/dev/null 2>&1 || die "Docker không chạy"
  docker buildx version >/dev/null 2>&1 || die "thiếu docker buildx"
  [ -d "$HOME/.azure" ] || die "chưa az login (không có ~/.azure): chạy az login --use-device-code qua Docker (xem README)"
fi

new_image="$IMAGE_REPO:$short"
echo "    ảnh mới: $new_image"
echo "    Pages: $PAGES_PROJECT ($PAGES_URL); Azure: $AZ_APP / $AZ_RESOURCE_GROUP"

# ---- 2. đường lùi: ảnh đang chạy ---------------------------------------------------------------
prev_image=""
if [ "$skip_server" = 0 ]; then
  info "Ảnh máy chủ đang chạy (đường lùi)"
  if [ "$dry" = 1 ]; then
    run az containerapp show -n "$AZ_APP" -g "$AZ_RESOURCE_GROUP" --query 'properties.template.containers[0].image' -o tsv
    prev_image="<ảnh-đang-chạy>"
  else
    prev_image="$(az containerapp show -n "$AZ_APP" -g "$AZ_RESOURCE_GROUP" \
      --query 'properties.template.containers[0].image' -o tsv | tr -d '\r')" \
      || die "không đọc được ảnh đang chạy từ Azure (đã az login chưa?)"
    [ -n "$prev_image" ] || die "Azure trả về ảnh rỗng"
    echo "    ĐANG CHẠY: $prev_image"
    echo "    Lùi lại nếu hỏng: az containerapp update -n $AZ_APP -g $AZ_RESOURCE_GROUP --image $prev_image"
  fi
fi

if [ "$dry" = 0 ] && [ "$yes" = 0 ]; then
  printf 'Phát hành %s (%s) lên mạng thật? [gõ "yes" để tiếp tục] ' "$tag" "$short"
  read -r ans; [ "$ans" = yes ] || die "đã huỷ"
fi

# ---- 3. giao diện: dựng + đưa lên Pages ---------------------------------------------------------
if [ "$skip_web" = 0 ]; then
  info "Giao diện: dựng (deploy/build-pages.sh) và đưa lên Cloudflare Pages"
  run "$here/build-pages.sh"
  if [ "$dry" = 1 ]; then
    echo "[dry-run] (cd deploy/pages && $WRANGLER pages deploy dist --project-name $PAGES_PROJECT --branch main --commit-hash $full --commit-message $tag)"
  else
    (cd "$here/pages" && $WRANGLER pages deploy dist --project-name "$PAGES_PROJECT" --branch main \
       --commit-hash "$full" --commit-message "$tag")
  fi
else
  info "Bỏ qua giao diện (--skip-web)"
fi

# ---- 4. máy chủ: dựng ảnh amd64, đẩy GHCR, cập nhật Azure ----------------------------------------
if [ "$skip_server" = 0 ]; then
  info "Máy chủ: dựng ảnh linux/amd64"
  (cd "$repo/vietnotion" && run docker buildx build --platform linux/amd64 --load -t "$new_image" .)
  info "Đẩy $new_image lên GHCR (cần đã docker login ghcr.io với token write:packages)"
  run docker push "$new_image"
  info "Cập nhật Azure Container Apps"
  run az containerapp update -n "$AZ_APP" -g "$AZ_RESOURCE_GROUP" --image "$new_image"
else
  info "Bỏ qua máy chủ (--skip-server)"
fi

# ---- 5. kiểm /api/health ------------------------------------------------------------------------
check_health() {
  url="$1/api/health"
  i=1
  while [ "$i" -le "$HEALTH_TRIES" ]; do
    if curl -fsS --max-time 20 "$url" >/dev/null 2>&1; then echo "    OK: $url"; return 0; fi
    echo "    chờ $url ($i/$HEALTH_TRIES)"; sleep 10; i=$((i + 1))
  done
  return 1
}
info "Kiểm sức khoẻ sau phát hành"
if [ "$dry" = 1 ]; then
  echo "[dry-run] curl -fsS $PAGES_URL/api/health   (thử tối đa $HEALTH_TRIES lần, cách 10 giây)"
else
  if check_health "$PAGES_URL"; then
    echo "Phát hành xong: $tag ($short)."
  else
    echo "LỖI: /api/health không đáp ứng sau khi thay." >&2
    [ -z "$prev_image" ] || echo "Lùi lại: az containerapp update -n $AZ_APP -g $AZ_RESOURCE_GROUP --image $prev_image" >&2
    exit 1
  fi
fi
[ "$dry" = 0 ] || echo "Dry-run xong: không dựng, không đẩy, không thay gì."
