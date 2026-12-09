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
