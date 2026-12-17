//! Nhà cung cấp mô hình thật: một mô hình ngôn ngữ nhỏ (mặc định Gemma 3 4B) chạy bằng llama.cpp
//! server trên hạ tầng của chính VietNotion (container riêng, chỉ máy chủ gọi được). Quyết định
//! 2026-12-15. Giao thức là kiểu OpenAI (`/v1/chat/completions`), nên đổi sang máy chủ khác cùng
//! chuẩn (vLLM, Ollama) chỉ là đổi địa chỉ.
//!
//! Đây là đường ra duy nhất tới mô hình, và nó nằm trong gateway: [`LocalModelProvider::complete`]
//! chỉ nhận [`SealedPrompt`] — văn bản đã che định danh. Ngoài ra chỉ có một lời gọi không mang văn
//! bản người dùng: hỏi máy mô hình đã sẵn sàng chưa (`/health`), cũng là cách đánh thức máy đang tắt.
//! Bài kiểm `local_model_only_sends_the_sealed_prompt` trong `no_bypass.rs` canh các điều này.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::provider::{ModelProvider, ProviderError};
use crate::sealed::{ModelReply, SealedPrompt, Task};

/// CPU chậm: giới hạn độ dài đầu vào để một lần gọi không quá vài chục giây.
const MAX_INPUT_CHARS: usize = 6_000;

/// Dặn chung cho mọi việc: giữ nguyên chỗ giữ định danh.
const KEEP_PLACEHOLDERS: &str = "Các mã trong ngoặc vuông viết hoa như [HO_TEN_1], [SDT_2], [CCCD_1] là thông tin đã được che để bảo vệ quyền riêng tư: giữ nguyên y hệt khi cần nhắc tới, không đoán, không dịch, không thay đổi.";

pub struct LocalModelProvider {
    http: reqwest::Client,
    base: String,
    model: String,
    /// Khi có (đặt bằng `VIETNOTION_LLM_API_KEY`), mô hình là dịch vụ ngoài chuẩn OpenAI như Gemini
    /// (`.../v1beta/openai`): gửi kèm khoá, đường chat là `{base}/chat/completions`.
    api_key: Option<String>,
}

impl LocalModelProvider {
    /// `base` là địa chỉ nội bộ của máy mô hình (ví dụ `http://vietnotion-llm`), do người vận
    /// hành cấu hình qua biến môi trường, không bao giờ lấy từ yêu cầu của người dùng.
    pub fn new(base: &str, model: &str) -> Result<Self, ProviderError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(240))
            .no_proxy()
            .build()
            .map_err(|error| ProviderError::Failed(error.to_string()))?;
        Ok(Self {
            http,
            base: base.trim_end_matches('/').to_string(),
            model: model.to_string(),
            api_key: None,
        })
    }

    pub fn with_api_key(mut self, key: &str) -> Self {
        self.api_key = Some(key.trim().to_string()).filter(|key| !key.is_empty());
        self
    }

    fn url(&self, path: &str) -> String {
        // llama.cpp: `/v1/chat/completions`, `/health`. Dịch vụ ngoài có khoá: `/chat/completions`, `/models`.
        match (&self.api_key, path) {
            (None, "chat") => format!("{}/v1/chat/completions", self.base),
            (None, _) => format!("{}/health", self.base),
            (Some(_), "chat") => format!("{}/chat/completions", self.base),
            (Some(_), _) => format!("{}/models", self.base),
        }
    }

    fn authorize(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(key) => request.bearer_auth(key),
            None => request,
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Máy mô hình đã nạp xong mô hình và trả lời được chưa. Không gửi văn bản nào; gọi tới cũng
    /// là cách đánh thức máy đang tắt (Azure bật lại khi có yêu cầu đầu tiên).
    pub async fn status(&self) -> Result<bool, ProviderError> {
        let response = self
            .authorize(self.http.get(self.url("status")))
            .timeout(Duration::from_secs(5))
            .send()
            .await
            .map_err(|error| ProviderError::Failed(error.to_string()))?;
        Ok(response.status().is_success())
    }
}

/// Lời dặn hệ thống và số chữ tối đa được sinh cho từng việc.
pub(crate) fn instructions(task: &Task) -> (String, u32) {
    let (text, limit) = match task {
        Task::Write => (
            "Bạn là trợ lý viết trong ứng dụng ghi chú VietNotion. Viết tiếp nội dung người dùng đưa, cùng giọng văn và ngôn ngữ, khoảng 2–4 câu. Chỉ trả về phần viết thêm, không lặp lại đoạn gốc, không giải thích.".to_string(),
            220,
        ),
        Task::Summarize => (
            "Bạn là trợ lý tóm tắt trong ứng dụng ghi chú VietNotion. Tóm tắt nội dung người dùng đưa bằng tiếng Việt thành 3–5 gạch đầu dòng ngắn, mỗi dòng bắt đầu bằng \"- \". Chỉ trả về phần tóm tắt.".to_string(),
            300,
        ),
        Task::Translate { target_language } => (
            format!("Bạn là người dịch trong ứng dụng ghi chú VietNotion. Dịch nội dung người dùng đưa sang {target_language}. Giữ nguyên số dòng và ký hiệu đầu dòng (#, -, 1., >). Chỉ trả về bản dịch."),
            700,
        ),
        Task::Answer => (
            "Bạn là trợ lý hỏi đáp tài liệu nội bộ của VietNotion. Dòng đầu là câu hỏi, sau đó là các nguồn đánh số [1], [2]… Chỉ dùng thông tin có trong các nguồn đó, không suy đoán thêm. Trả lời bằng tiếng Việt, ngắn gọn (tối đa 5 câu); ghi số nguồn ngay sau ý dùng nó, mỗi số một cặp ngoặc, ví dụ [1][3]. Nếu không nguồn nào trả lời trực tiếp câu hỏi, chỉ viết đúng một câu: \"Không tìm thấy trong tài liệu.\"".to_string(),
            350,
        ),
    };
    (format!("{text}\n{KEEP_PLACEHOLDERS}"), limit)
}

/// Cắt văn bản đã che cho vừa giới hạn, ở ranh giới ký tự.
fn clip(text: &str) -> &str {
    match text.char_indices().nth(MAX_INPUT_CHARS) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

#[async_trait]
impl ModelProvider for LocalModelProvider {
    async fn complete(&self, prompt: SealedPrompt) -> Result<ModelReply, ProviderError> {
        let (system, limit) = instructions(prompt.task());
        let response = self
            .authorize(self.http.post(self.url("chat")))
            .json(&json!({
                "model": self.model,
                "stream": false,
                "temperature": 0.3,
                "max_tokens": limit,
                "messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": clip(prompt.masked_text())},
                ],
            }))
            .send()
            .await
            .map_err(|error| {
                ProviderError::Failed(if error.is_connect() || error.is_timeout() {
                    "mô hình đang khởi động hoặc quá tải, thử lại sau khoảng một phút".to_string()
                } else {
                    error.to_string()
                })
            })?;
        let status = response.status();
        if !status.is_success() {
            return Err(ProviderError::Failed(format!("mô hình trả mã {status}")));
        }
        let body: Value = response.json().await.map_err(|error| ProviderError::Failed(error.to_string()))?;
        let text = body
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| ProviderError::Failed("phản hồi của mô hình không có nội dung".into()))?;
        Ok(ModelReply::new(text.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moi_viec_deu_dan_giu_cho_giu_dinh_danh() {
        for task in [Task::Write, Task::Summarize, Task::Translate { target_language: "tiếng Anh".into() }, Task::Answer] {
            let (system, limit) = instructions(&task);
            assert!(system.contains("[HO_TEN_1]"), "{task:?}");
            assert!(limit > 0);
        }
        assert!(instructions(&Task::Translate { target_language: "tiếng Anh".into() }).0.contains("tiếng Anh"));
    }

    #[test]
    fn cat_dau_vao_o_ranh_gioi_ky_tu() {
        let long = "ệ".repeat(MAX_INPUT_CHARS + 10);
        assert_eq!(clip(&long).chars().count(), MAX_INPUT_CHARS);
        assert_eq!(clip("ngắn"), "ngắn");
    }
}
