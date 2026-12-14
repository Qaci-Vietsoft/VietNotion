#!/bin/sh
# Dựng giao diện cho Cloudflare Pages vào deploy/pages/dist (không đụng static/ của máy chủ).
# Cần các biến VITE_FIREBASE_* (cấu hình web Firebase, không phải bí mật) trong môi trường
# hoặc trong deploy/pages/.env.production.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
if [ -f "$here/pages/.env.production" ]; then
  set -a; . "$here/pages/.env.production"; set +a
fi
: "${VITE_FIREBASE_API_KEY:?thiếu VITE_FIREBASE_API_KEY}"
: "${VITE_FIREBASE_AUTH_DOMAIN:?thiếu VITE_FIREBASE_AUTH_DOMAIN}"
: "${VITE_FIREBASE_PROJECT_ID:?thiếu VITE_FIREBASE_PROJECT_ID}"
cd "$here/../web"
npm ci
npx tsc --noEmit
npx vite build --outDir "$here/pages/dist" --emptyOutDir
cp "$here/pages/_headers" "$here/pages/dist/_headers"
echo "Đã dựng vào $here/pages/dist"
