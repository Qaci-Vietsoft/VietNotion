//! Nhà cung cấp mô hình giả, tiền định, dùng cho kiểm thử và cho chạy thử ở máy cá nhân.
//!
//! Nó không hiểu ngôn ngữ; nó chỉ làm đúng những gì luồng xem trước / chấp nhận / hoàn
//! tác cần kiểm được: trả về kết quả ổn định theo từng việc, giữ nguyên cấu trúc khối khi
//! dịch, và **không bao giờ chạm vào chỗ giữ định danh** để bước khôi phục ở gateway còn
//! việc mà làm.

use async_trait::async_trait;

use crate::provider::{ModelProvider, ProviderError};
use crate::sealed::{ModelReply, SealedPrompt, Task};

/// Nhà cung cấp giả tiền định: cùng đầu vào luôn cho cùng đầu ra.
#[derive(Debug, Default, Clone, Copy)]
pub struct DeterministicFakeProvider;

#[async_trait]
impl ModelProvider for DeterministicFakeProvider {
    async fn complete(&self, prompt: SealedPrompt) -> Result<ModelReply, ProviderError> {
        Ok(ModelReply::new(answer(prompt.masked_text(), prompt.task())))
    }
}

/// Câu trả lời tiền định cho một lời nhắc đã che.
fn answer(masked: &str, task: &Task) -> String {
    let lines: Vec<&str> = masked.lines().collect();
    match task {
        Task::Summarize => {
            let points: Vec<String> = lines
                .iter()
                .map(|line| first_clause(strip_marker(line).1).to_string())
                .filter(|point| !point.is_empty())
                .collect();
            format!("Tóm tắt {} đoạn: {}", points.len(), points.join(" "))
        }
        Task::Translate { target_language } => lines
            .iter()
            .map(|line| {
                let (marker, body) = strip_marker(line);
                format!("{marker}{target_language}: {body}")
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Task::Answer => answer_from_sources(masked),
        Task::Write => {
            let seed = lines
                .last()
                .map(|line| first_clause(strip_marker(line).1))
                .unwrap_or_default();
            format!("Viết tiếp: {seed}")
        }
    }
}

/// Tách phần đánh dấu khối ở đầu dòng (tiêu đề, gạch đầu dòng, danh sách có số, trích
/// dẫn) khỏi phần nội dung, để bản dịch giữ nguyên cấu trúc khối.
fn strip_marker(line: &str) -> (&str, &str) {
    let trimmed_len = line.len() - line.trim_start().len();
    let (indent, rest) = line.split_at(trimmed_len);
    let marker_len = heading_marker(rest)
        .or_else(|| bullet_marker(rest))
        .or_else(|| ordered_marker(rest))
        .unwrap_or(0);
    (
        &line[..indent.len() + marker_len],
        rest[marker_len..].trim_start(),
    )
}

fn heading_marker(rest: &str) -> Option<usize> {
    let hashes = rest.bytes().take_while(|b| *b == b'#').count();
    (hashes > 0 && rest.as_bytes().get(hashes) == Some(&b' ')).then_some(hashes + 1)
}

fn bullet_marker(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    (matches!(bytes.first(), Some(b'-' | b'*' | b'>')) && bytes.get(1) == Some(&b' ')).then_some(2)
}

fn ordered_marker(rest: &str) -> Option<usize> {
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let bytes = rest.as_bytes();
    (digits > 0 && bytes.get(digits) == Some(&b'.') && bytes.get(digits + 1) == Some(&b' '))
        .then_some(digits + 2)
}

/// Mệnh đề đầu tiên của một dòng: tới dấu chấm câu đầu tiên, hoặc cả dòng.
fn first_clause(body: &str) -> &str {
    match body.find(['.', ';', '!', '?']) {
        Some(end) => body[..end].trim_end(),
        None => body.trim_end(),
    }
}

/// Câu sẽ trả khi không nguồn nào nói tới câu hỏi. Máy chủ dựa vào việc có nguồn khớp hay
/// không (không phải vào câu chữ này) để đề nghị mở rộng phạm vi.
pub const NOT_FOUND: &str = "Không tìm thấy thông tin để trả lời trong phạm vi được phép.";

/// Trả lời giả lập: lấy tối đa ba dòng nguồn chứa nhiều từ của câu hỏi nhất, kèm số nguồn.
///
/// Văn bản vào có dạng `Câu hỏi: …`, một dòng trống, rồi từng nguồn mở đầu bằng `[n] Tiêu đề`.
/// So khớp không dấu nên câu hỏi gõ không dấu vẫn tìm được dòng có dấu.
fn answer_from_sources(masked: &str) -> String {
    let mut lines = masked.lines();
    let question = lines
        .next()
        .and_then(|line| line.strip_prefix("Câu hỏi:"))
        .unwrap_or_default();
    let asked = words(question);
    let wanted: Vec<String> = asked
        .iter()
        .filter(|word| word.chars().count() >= 2 && !STOP.contains(&word.as_str()))
        .cloned()
        .collect();
    // Cặp âm tiết liền nhau của câu hỏi: "nghi phep" chứ không phải "nghi" và "phep" rời.
    let pairs: Vec<(&str, &str)> = asked
        .windows(2)
        .map(|pair| (pair[0].as_str(), pair[1].as_str()))
        .collect();

    // Gom dòng theo nguồn trước, để khi khớp một tiêu đề thì lấy được các dòng thuộc mục đó.
    let mut rows: Vec<(usize, &str)> = Vec::new();
    // Tên từng nguồn: dòng trong trang "Quy trình nghỉ phép" là về nghỉ phép dù không nhắc lại
    // chữ đó — người đọc vẫn hiểu vậy, nên tên trang cũng được tính khi chấm điểm.
    let mut titles: Vec<Vec<String>> = vec![Vec::new()];
    let mut source = 0usize;
    for line in lines {
        let trimmed = line.trim();
        if let Some((number, title)) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
            .and_then(|(n, title)| n.parse::<usize>().ok().map(|n| (n, title)))
        {
            source = number;
            titles.resize(number + 1, Vec::new());
            titles[number] = words(title);
            continue;
        }
        let body = strip_marker(trimmed).1.trim();
        if source == 0 || body.is_empty() || body.chars().all(|c| matches!(c, '|' | '-' | ' ')) {
            continue;
        }
        rows.push((source, trimmed));
    }

    let pair_count = |have: &[String]| {
        have.windows(2)
            .filter(|w| pairs.iter().any(|(a, b)| w[0] == *a && w[1] == *b))
            .count()
    };
    // (điểm, thứ tự, khớp ngay trong nội dung hay chỉ nhờ tên trang)
    let mut scored: Vec<(usize, usize, bool)> = Vec::new();
    for (order, (source, raw)) in rows.iter().enumerate() {
        let have = words(strip_marker(raw).1);
        let title = titles.get(*source).cloned().unwrap_or_default();
        let content_pairs = pair_count(&have);
        let title_pairs = pair_count(&title);
        let word_hits = wanted.iter().filter(|word| have.contains(word)).count();
        // Câu hỏi nhiều âm tiết thì dòng phải trùng ít nhất một cặp; một âm tiết trùng rời
        // (như "trình" trong "Lộ trình" và "Quy trình") không đủ để coi là liên quan.
        let in_content = if pairs.is_empty() {
            word_hits > 0
        } else {
            content_pairs > 0
        };
        if in_content || title_pairs > 0 {
            scored.push((
                content_pairs * 3 + title_pairs + word_hits,
                order,
                in_content,
            ));
        }
    }
    // Tên trang chỉ giúp khi nội dung không nhắc trực tiếp: có dòng khớp ngay trong nội dung
    // thì bỏ các dòng chỉ khớp nhờ tên trang, kẻo "Sổ tay nhân viên" kéo theo mọi dòng của nó.
    if scored.iter().any(|&(_, _, in_content)| in_content) {
        scored.retain(|&(_, _, in_content)| in_content);
    }
    if scored.is_empty() {
        return NOT_FOUND.to_string();
    }
    // Nhiều từ khớp trước; bằng nhau thì giữ thứ tự trong nguồn.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let picked: Vec<String> = scored
        .iter()
        .take(3)
        .map(|&(_, order, _)| {
            let (source, raw) = rows[order];
            let body = strip_marker(raw).1.trim().trim_matches('|').trim();
            // Khớp vào một tiêu đề: câu trả lời là nội dung của mục đó, không phải cái tên mục.
            let section: Vec<&str> = if raw.starts_with('#') {
                rows[order + 1..]
                    .iter()
                    .take_while(|(s, line)| *s == source && !line.starts_with('#'))
                    .take(4)
                    .map(|(_, line)| strip_marker(line).1.trim())
                    .collect()
            } else {
                Vec::new()
            };
            if section.is_empty() {
                format!("- {body} [{source}]")
            } else {
                format!("- {body}: {} [{source}]", section.join("; "))
            }
        })
        .collect();
    format!(
        "Theo các trang trong phạm vi được phép:\n{}",
        picked.join("\n")
    )
}

/// Từ ngắn hay gặp, không mang nghĩa để so khớp.
const STOP: &[&str] = &[
    "la", "gi", "co", "khong", "the", "nao", "cua", "va", "cac", "nhung", "duoc", "cho", "toi",
    "minh", "ve", "trong", "mot", "nay", "do", "thi", "o", "bao", "nhieu", "sao", "ai",
];

/// Tách từ không dấu, chữ thường, bỏ dấu câu.
fn words(text: &str) -> Vec<String> {
    vn_text::fold_diacritics(text)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_keeps_block_markers_and_line_count() {
        let masked = "# Tiêu đề\n- Mục một\n- Mục hai\n1. Bước đầu";
        let out = answer(
            masked,
            &Task::Translate {
                target_language: "en".to_string(),
            },
        );
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], "# en: Tiêu đề");
        assert_eq!(lines[1], "- en: Mục một");
        assert_eq!(lines[2], "- en: Mục hai");
        assert_eq!(lines[3], "1. en: Bước đầu");
    }

    #[test]
    fn summary_covers_exactly_the_selected_lines() {
        let out = answer("Đoạn một. Thêm.\nĐoạn hai. Thêm.", &Task::Summarize);
        assert_eq!(out, "Tóm tắt 2 đoạn: Đoạn một Đoạn hai");
    }

    #[test]
    fn placeholders_pass_through_untouched() {
        let out = answer("Liên hệ [TEN_1] qua [SDT_1].", &Task::Summarize);
        assert!(out.contains("[TEN_1]"));
        assert!(out.contains("[SDT_1]"));
    }
}
