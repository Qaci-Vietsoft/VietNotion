import type { DefaultReactSuggestionItem } from "@blocknote/react";

import type { VietNotionEditor } from "./schema";
import { matchesWords } from "./vietnamese";

/**
 * Gợi ý khi gõ `@` trong trang: **nhắc tên** một người (họ nhận thông báo) hoặc **liên kết tới một trang**.
 * Gõ không dấu cũng khớp ("@binh" ra "Bình"). Nguồn dữ liệu và việc gọi API do bên dùng truyền vào, nên
 * hàm này chỉ lo việc dựng danh sách và chèn chữ.
 */
export interface MentionSource {
  /** Người xem được trang này khớp `query` (máy chủ đã lọc quyền). */
  people: (query: string) => Promise<Array<{ id: number; name: string }>>;
  /** Các trang trong không gian, để chọn liên kết. */
  pages: Array<{ id: number; title: string }>;
  /** Trang đang soạn: không gợi ý liên kết tới chính nó. */
  current: number;
  /** Báo máy chủ đã nhắc tên một người (tạo thông báo). */
  onMention: (user: number) => void;
  /** Báo máy chủ đã liên kết tới một trang (tạo liên kết ngược). */
  onLink: (page: number) => void;
}

const display = (subject: string) => (subject.startsWith("dev:") ? subject.slice(4) : subject);
export const pageHref = (id: number) => `#page-${id}`;
export const MAX_PAGE_SUGGESTIONS = 8;

export async function mentionItems(editor: VietNotionEditor, source: MentionSource, query: string): Promise<DefaultReactSuggestionItem[]> {
    const people = await source.people(query).catch(() => []);
  const items: DefaultReactSuggestionItem[] = people.map((person) => {
    const name = display(person.name);
    return {
      title: name,
      group: "Nhắc tên",
      subtext: "Họ sẽ nhận được thông báo",
      onItemClick: () => {
        editor.insertInlineContent([{ type: "text", text: `@${name}`, styles: { bold: true } }, " "]);
        source.onMention(person.id);
      },
    };
  });
  // Chưa ai khác xem được trang: nói rõ vì sao không có ai để nhắc, thay vì để mục "Nhắc tên" biến mất.
  if (people.length === 0 && query.trim() === "") {
    items.push({
      title: "Chưa có ai khác xem được trang này",
      group: "Nhắc tên",
      subtext: "Hãy Chia sẻ trang trước, rồi gõ @ để nhắc tên họ",
      onItemClick: () => undefined,
    });
  }
  const pages = source.pages
    .filter((page) => page.id !== source.current && (query.trim() === "" || matchesWords(query, page.title)))
    .slice(0, MAX_PAGE_SUGGESTIONS);
  for (const page of pages) {
    items.push({
      title: page.title || "Trang không tên",
      group: "Liên kết trang",
      subtext: "Chèn liên kết tới trang này",
      onItemClick: () => {
        editor.insertInlineContent([{ type: "link", href: pageHref(page.id), content: page.title || "Trang không tên" }, " "]);
        source.onLink(page.id);
      },
    });
  }
  return items;
}
