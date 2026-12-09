//! Chuẩn hóa văn bản tiếng Việt dùng chung.
//!
//! Gồm: dựng NFC, bỏ dấu, `đ` thành `d`, số đọc bằng chữ thành chữ số, và ghép dãy số bị
//! tách qua nhiều câu — mỗi bước đều giữ ánh xạ vị trí về văn bản gốc, để sau khi khớp
//! mẫu trên dạng đối chiếu, phần còn lại của văn bản gốc không bị lệch khi che hoặc
//! khôi phục.

mod digits;
mod fold;
mod normalize;

pub use digits::{digit_runs, digit_runs_across_sentences, DigitRun};
pub use normalize::{fold as fold_text, fold_diacritics, normalize, to_nfc, Normalized};
