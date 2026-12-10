/**
 * Stub rỗng thay cho `@blocknote/core/emoji-data` khi đóng gói.
 *
 * `EditorSurface` tắt `emojiPicker={false}`, nên trình duyệt không bao giờ dùng bộ chọn
 * biểu tượng cảm xúc. Nếu không thay thế, `import("@blocknote/core/emoji-data")` trong
 * `@blocknote/react` sẽ kéo theo 24 chunk tên emoji theo ngôn ngữ (~3 MB) vào thư mục tĩnh.
 */
export async function loadFrimousseData() {
  return { emojis: [], categories: [], skinTones: [] };
}

export async function searchEmojis() {
  return [];
}
