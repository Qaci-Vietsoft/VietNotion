/** Liên kết tới một trang: `#/p/<id>` — dạng hộp chia sẻ chép ra và thanh địa chỉ hiện. */
export function linkedPage(hash: string): number | null {
  const match = /^#\/p\/(\d+)$/.exec(hash);
  return match ? Number(match[1]) : null;
}

/** Địa chỉ đầy đủ tới trang `page` trên bản đang chạy. */
export function pageLink(page: number): string {
  return `${window.location.origin}${window.location.pathname}#/p/${page}`;
}
