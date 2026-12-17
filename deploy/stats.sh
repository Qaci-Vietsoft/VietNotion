#!/bin/sh
# Thống kê sử dụng VietNotion từ bảng usage_daily (ngày · người · tính năng · số lần).
#
#   deploy/stats.sh            # tóm tắt: số người dùng ngày/tuần/tháng, người mới, quay lại, tính năng
#   deploy/stats.sh csv > a.csv # xuất số liệu thô (day,user_id,feature,count) để mở bằng Excel
#
# Địa chỉ cơ sở dữ liệu lấy từ STATS_DATABASE_URL, nếu không có thì NEON_TECH_URL trong .env ở gốc
# repo. Không in địa chỉ ra màn hình. Mọi truy vấn chạy ở chế độ chỉ đọc. Cần psql, hoặc Docker để
# chạy psql trong ảnh postgres:18-alpine. Ngày tính theo giờ Việt Nam.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
url="${STATS_DATABASE_URL:-}"
if [ -z "$url" ] && [ -f "$root/.env" ]; then
  url="$(sed -n 's/^NEON_TECH_URL=//p' "$root/.env" | tr -d "\"'")"
fi
: "${url:?đặt STATS_DATABASE_URL hoặc NEON_TECH_URL trong .env}"

run_sql() {
  if command -v psql >/dev/null 2>&1; then
    PGOPTIONS="-c default_transaction_read_only=on -c timezone=Asia/Ho_Chi_Minh" DATABASE_URL="$url" \
      sh -c 'psql "$DATABASE_URL" -X -q "$@"' psql "$@"
  else
    docker run --rm -i -e DATABASE_URL="$url" \
      -e PGOPTIONS="-c default_transaction_read_only=on -c timezone=Asia/Ho_Chi_Minh" \
      postgres:18-alpine sh -c 'psql "$DATABASE_URL" -X -q "$@"' psql "$@"
  fi
}

if [ "${1:-}" = "csv" ]; then
  run_sql -c "\\copy (SELECT day, user_id, feature, count FROM usage_daily ORDER BY day, user_id, feature) TO STDOUT WITH CSV HEADER"
  exit 0
fi

run_sql -P footer=off <<'SQL'
\echo '== Tổng quan'
WITH today AS (SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS d),
active AS (SELECT day, user_id FROM usage_daily WHERE feature = 'mo_app')
SELECT
  (SELECT count(*) FROM users)                                                           AS "tổng tài khoản",
  (SELECT count(*) FROM users, today WHERE (created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date > d - 7) AS "mới 7 ngày",
  (SELECT count(DISTINCT user_id) FROM active, today WHERE day = d)                      AS "dùng hôm nay",
  (SELECT count(DISTINCT user_id) FROM active, today WHERE day > d - 7)                  AS "dùng 7 ngày",
  (SELECT count(DISTINCT user_id) FROM active, today WHERE day > d - 30)                 AS "dùng 30 ngày",
  (SELECT min(day) FROM usage_daily)                                                     AS "có số liệu từ";

\echo '== Theo ngày (14 ngày gần nhất)'
WITH days AS (
  SELECT generate_series((now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date - 13,
                         (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date, '1 day')::date AS d
)
SELECT to_char(d, 'DD/MM') AS "ngày",
  (SELECT count(DISTINCT user_id) FROM usage_daily WHERE feature = 'mo_app' AND day = d) AS "người dùng",
  (SELECT count(*) FROM users WHERE (created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date = d) AS "tài khoản mới",
  (SELECT coalesce(sum(count), 0) FROM usage_daily WHERE feature = 'mo_app' AND day = d) AS "lượt gọi"
FROM days ORDER BY d DESC;

\echo '== Tính năng (30 ngày)'
SELECT feature AS "tính năng", count(DISTINCT user_id) AS "số người", sum(count) AS "số lần"
FROM usage_daily
WHERE feature <> 'mo_app' AND day > (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date - 30
GROUP BY feature ORDER BY 2 DESC, 3 DESC;

\echo '== Quay lại sau 7 ngày (trong số người bắt đầu dùng từ 7 ngày trước trở về trước)'
WITH first AS (
  SELECT user_id, min(day) AS start FROM usage_daily WHERE feature = 'mo_app' GROUP BY user_id
), eligible AS (
  SELECT * FROM first WHERE start <= (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date - 7
)
SELECT count(*) AS "đủ 7 ngày",
  count(*) FILTER (WHERE EXISTS (
    SELECT 1 FROM usage_daily u WHERE u.user_id = eligible.user_id AND u.feature = 'mo_app' AND u.day >= eligible.start + 7
  )) AS "có quay lại",
  CASE WHEN count(*) = 0 THEN '-' ELSE round(100.0 * count(*) FILTER (WHERE EXISTS (
    SELECT 1 FROM usage_daily u WHERE u.user_id = eligible.user_id AND u.feature = 'mo_app' AND u.day >= eligible.start + 7
  )) / count(*)) || '%' END AS "tỉ lệ"
FROM eligible;
SQL
