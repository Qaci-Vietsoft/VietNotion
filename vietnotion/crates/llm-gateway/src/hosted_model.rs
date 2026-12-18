//! Dịch vụ AI người dùng tự chọn bằng khoá API của chính họ: Claude (Anthropic), OpenAI, Gemini.
//!
//! Khoá đi từ trình duyệt kèm từng yêu cầu, máy chủ dựng nhà cung cấp này cho đúng một lần gọi rồi
//! bỏ. Khoá không được lưu, không ghi nhật ký, không xuất hiện trong thông báo lỗi (thông báo chỉ
//! dựa vào mã trạng thái, không chép thân phản hồi của dịch vụ). Địa chỉ là ba hằng cố định bên
//! dưới, người dùng không đặt được địa chỉ nào khác.
//!
//! Như hai đường ra kia, [`HostedModelProvider::complete`] chỉ nhận [`SealedPrompt`]: văn bản đã che
//! định danh. Bài kiểm `hosted_model_only_sends_the_sealed_prompt` trong `no_bypass.rs` canh điều này.

use std::sync::OnceLock;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::local_model::instructions;
use crate::provider::{ModelProvider, ProviderError};
use crate::sealed::{ModelReply, SealedPrompt};

const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
const OPENAI_URL: &str = "https://api.openai.com/v1/chat/completions";
const GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions";
const ANTHROPIC_VERSION: &str = "2026-10-21";

/// Dịch vụ mạnh hơn mô hình CPU nhiều: cho đầu vào dài hơn.
const MAX_INPUT_CHARS: usize = 24_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostedVendor {
    Anthropic,
    OpenAi,
    Gemini,
}

impl HostedVendor {
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim() {
            "anthropic" => Some(Self::Anthropic),
            "openai" => Some(Self::OpenAi),
            "gemini" => Some(Self::Gemini),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Anthropic => "Claude",
            Self::OpenAi => "OpenAI",
            Self::Gemini => "Gemini",
        }
    }
}

/// Không derive `Debug`: khoá không được lọt vào bất kỳ dòng in nào.
pub struct HostedModelProvider {
    vendor: HostedVendor,
    model: String,
    key: String,
}

/// Tên mô hình: chữ, số và `.-_:`; không khoảng trắng, không ký tự điều khiển.
fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 100
        && model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
}

/// Khoá: ký tự in được, không khoảng trắng, độ dài hợp lý.
fn valid_key(key: &str) -> bool {
    (10..=400).contains(&key.len()) && key.chars().all(|c| c.is_ascii_graphic())
}

fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(180))
            .no_proxy()
            .build()
            .expect("dựng khách HTTP")
    })
}

impl HostedModelProvider {
    pub fn new(vendor: HostedVendor, model: &str, key: &str) -> Result<Self, ProviderError> {
        let (model, key) = (model.trim(), key.trim());
        if !valid_model(model) {
            return Err(ProviderError::Failed("tên mô hình không hợp lệ".into()));
        }
        if !valid_key(key) {
            return Err(ProviderError::Failed("khoá API không hợp lệ".into()));
        }
        Ok(Self {
            vendor,
            model: model.to_string(),
            key: key.to_string(),
        })
    }

    pub fn vendor(&self) -> HostedVendor {
        self.vendor
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Thông báo lỗi chỉ từ mã trạng thái, không chép thân phản hồi (có thể nhắc lại khoá).
    fn failure(&self, status: reqwest::StatusCode) -> ProviderError {
        let vendor = self.vendor.label();
        ProviderError::Failed(match status.as_u16() {
            401 | 403 => format!("{vendor} từ chối khoá API: khoá sai, đã bị thu hồi hoặc không có quyền dùng mô hình này"),
            404 => format!("{vendor} không có mô hình “{}”", self.model),
            429 => format!("{vendor} báo hết hạn mức hoặc gọi quá nhanh, thử lại sau"),
            // Gemini trả 400 cả khi khoá sai, nên nhắc kiểm cả hai.
            400 | 422 => format!("{vendor} không nhận yêu cầu: kiểm tra lại khoá API và tên mô hình “{}”", self.model),
            code if code >= 500 => format!("{vendor} đang gặp sự cố (mã {code}), thử lại sau"),
            code => format!("{vendor} trả mã {code}"),
        })
    }
}

/// Cắt văn bản đã che cho vừa giới hạn, ở ranh giới ký tự.
fn clip(text: &str) -> &str {
    match text.char_indices().nth(MAX_INPUT_CHARS) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

/// Mô hình hiện nay đều "nghĩ" trước khi viết và tính phần đó vào hạn mức đầu ra, nên hạn mức của
/// mô hình CPU (vài trăm token) quá ít.
fn budget(limit: u32) -> u32 {
    (limit * 8).max(2048)
}

#[async_trait]
impl ModelProvider for HostedModelProvider {
    async fn complete(&self, prompt: SealedPrompt) -> Result<ModelReply, ProviderError> {
        let (system, limit) = instructions(prompt.task());
        let input = clip(prompt.masked_text());
        let request = match self.vendor {
            HostedVendor::Anthropic => http()
                .post(ANTHROPIC_URL)
                .header("x-api-key", &self.key)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .json(&json!({
                    "model": self.model,
                    "max_tokens": budget(limit),
                    "system": system,
                    "messages": [{"role": "user", "content": input}],
                })),
            HostedVendor::OpenAi => http().post(OPENAI_URL).bearer_auth(&self.key).json(&json!({
                "model": self.model,
                "max_completion_tokens": budget(limit),
                "reasoning_effort": "low",
                "messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": input},
                ],
            })),
            HostedVendor::Gemini => http().post(GEMINI_URL).bearer_auth(&self.key).json(&json!({
                "model": self.model,
                "max_tokens": budget(limit),
                "reasoning_effort": "low",
                "messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": input},
                ],
            })),
        };
        let response = request.send().await.map_err(|error| {
            ProviderError::Failed(if error.is_timeout() {
                format!("{} không trả lời kịp, thử lại sau", self.vendor.label())
            } else {
                format!("không kết nối được {}", self.vendor.label())
            })
        })?;
        let status = response.status();
        if !status.is_success() {
            return Err(self.failure(status));
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| ProviderError::Failed(format!("phản hồi của {} không đọc được", self.vendor.label())))?;
        let text = match self.vendor {
            HostedVendor::Anthropic => body
                .get("content")
                .and_then(Value::as_array)
                .and_then(|parts| {
                    parts
                        .iter()
                        .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
                        .filter_map(|part| part.get("text").and_then(Value::as_str))
                        .reduce(|_, last| last)
                }),
            HostedVendor::OpenAi | HostedVendor::Gemini => body.pointer("/choices/0/message/content").and_then(Value::as_str),
        }
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| ProviderError::Failed(format!("{} không trả về nội dung", self.vendor.label())))?;
        Ok(ModelReply::new(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chi_nhan_ba_dich_vu_co_dinh() {
        assert_eq!(HostedVendor::parse("anthropic"), Some(HostedVendor::Anthropic));
        assert_eq!(HostedVendor::parse("openai"), Some(HostedVendor::OpenAi));
        assert_eq!(HostedVendor::parse("gemini"), Some(HostedVendor::Gemini));
        assert_eq!(HostedVendor::parse("https://evil.example"), None);
    }

    #[test]
    fn ten_mo_hinh_va_khoa_phai_hop_le() {
        assert!(HostedModelProvider::new(HostedVendor::Anthropic, "claude-sonnet-5-5", "sk-ant-0123456789").is_ok());
        assert!(HostedModelProvider::new(HostedVendor::OpenAi, "gpt 6", "sk-0123456789").is_err());
        assert!(HostedModelProvider::new(HostedVendor::OpenAi, "../models", "sk-0123456789").is_err());
        assert!(HostedModelProvider::new(HostedVendor::Gemini, "gemini-3.8-flash", "short").is_err());
        assert!(HostedModelProvider::new(HostedVendor::Gemini, "gemini-3.8-flash", "key with space 123").is_err());
    }

    #[test]
    fn thong_bao_loi_khong_chua_khoa() {
        let key = "sk-secret-0123456789abcdef";
        let provider = HostedModelProvider::new(HostedVendor::OpenAi, "gpt-6.2-sol", key).unwrap();
        for code in [400, 401, 403, 404, 429, 500, 503, 418] {
            let message = provider.failure(reqwest::StatusCode::from_u16(code).unwrap()).to_string();
            assert!(!message.contains(key), "{code}: {message}");
            assert!(!message.is_empty());
        }
    }

    #[test]
    fn han_muc_du_cho_mo_hinh_co_suy_nghi() {
        assert_eq!(budget(220), 2048);
        assert_eq!(budget(700), 5600);
    }
}
