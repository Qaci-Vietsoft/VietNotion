use std::collections::BTreeSet;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pii_shield::{PiiKind, PiiShield, Redaction, ShieldError, ShieldSession};

use crate::provider::{ModelProvider, ProviderError};
use crate::sealed::{SealedPrompt, Task};

/// Lỗi của một lần gọi qua gateway.
#[derive(Debug)]
pub enum GatewayError {
    /// Lớp che định danh gặp lỗi. Không byte nào rời hệ thống.
    Shield(ShieldError),
    /// Lần gọi mô hình vượt thời gian chờ đã định.
    Timeout(Duration),
    /// Nhà cung cấp mô hình báo lỗi.
    Provider(ProviderError),
}

impl GatewayError {
    /// Lần gọi này có thực sự gửi gì ra ngoài hay không. Lỗi lớp che luôn là "chưa gửi".
    pub fn text_left_the_system(&self) -> bool {
        !matches!(self, GatewayError::Shield(_))
    }
}

impl fmt::Display for GatewayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shield(error) => write!(f, "{error}"),
            Self::Timeout(limit) => write!(
                f,
                "mô hình ngôn ngữ không trả lời trong {} ms, nội dung trang không thay đổi",
                limit.as_millis()
            ),
            Self::Provider(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for GatewayError {}

impl From<ShieldError> for GatewayError {
    fn from(error: ShieldError) -> Self {
        Self::Shield(error)
    }
}

/// Kết quả một lần gọi qua gateway.
#[derive(Debug)]
pub struct Completion {
    /// Văn bản đã khôi phục chỗ giữ, sẵn sàng hiện cho người đã có quyền xem nguồn.
    pub text: String,
    /// Đúng chuỗi ký tự đã rời hệ thống. Luôn là bản đã che, dùng để kiểm toán.
    pub prompt_sent: String,
    /// Loại định danh nhạy cảm chỉ được trả về ở dạng che một phần ([`Gateway::send_guarded`]).
    pub withheld: BTreeSet<PiiKind>,
}

/// Cửa duy nhất để gọi mô hình ngôn ngữ.
///
/// Bảo đảm không thể đi vòng được dựng bằng hệ thống kiểu, không bằng quy ước:
/// [`crate::ModelProvider::complete`] chỉ nhận [`SealedPrompt`], mà hàm tạo của
/// `SealedPrompt` là `pub(crate)` và chỉ [`Gateway::send`] gọi tới. Mã ngoài crate này
/// không dựng được một `SealedPrompt`, nên không gọi được mô hình; mã trong crate này chỉ
/// có một chỗ gọi duy nhất, và bài kiểm `tests/no_bypass.rs` fail nếu xuất hiện chỗ thứ
/// hai.
pub struct Gateway {
    shield: PiiShield,
    provider: Arc<dyn ModelProvider>,
    timeout: Duration,
    bytes_sent: AtomicU64,
    calls_sent: AtomicU64,
}

impl Gateway {
    /// Dựng gateway với lớp che định danh đầy đủ và một nhà cung cấp mô hình.
    pub fn new(provider: Arc<dyn ModelProvider>, timeout: Duration) -> Self {
        Self {
            shield: PiiShield::new(),
            provider,
            timeout,
            bytes_sent: AtomicU64::new(0),
            calls_sent: AtomicU64::new(0),
        }
    }

    /// Tổng số byte đã thực sự rời hệ thống qua gateway (luôn là văn bản đã che).
    /// Rào chắn đầu ra cho văn bản sắp hiện cho người đọc: che một phần mọi định danh nhạy cảm
    /// bằng đúng lớp nhận dạng của gateway. Không gửi gì đi.
    pub fn redact_shown(&self, text: &str) -> Result<Redaction, ShieldError> {
        self.shield.redact_sensitive(text)
    }

    pub fn bytes_sent(&self) -> u64 {
        self.bytes_sent.load(Ordering::SeqCst)
    }

    /// Số lần đã thực sự gọi tới mô hình.
    pub fn calls_sent(&self) -> u64 {
        self.calls_sent.load(Ordering::SeqCst)
    }

    /// Che `text`, gọi mô hình, rồi khôi phục chỗ giữ trong câu trả lời.
    ///
    /// Thứ tự này là bất biến của sản phẩm: nếu bước che lỗi, hàm trả về
    /// [`GatewayError::Shield`] **trước khi** chạm tới nhà cung cấp, nên không byte nào
    /// rời hệ thống. Bảng ánh xạ chỗ giữ nằm trong `session`, chỉ ở bộ nhớ, và không bao
    /// giờ được gửi đi hay ghi vào nhật ký.
    pub async fn send(
        &self,
        session: &mut ShieldSession,
        task: Task,
        text: &str,
    ) -> Result<Completion, GatewayError> {
        self.call(session, task, text, false).await
    }

    /// Như [`Gateway::send`], nhưng câu trả lời đi qua rào chắn đầu ra: tên người khôi phục đầy
    /// đủ, còn căn cước, số điện thoại, mã số thuế, BHXH, biển số, thư điện tử chỉ trả về dạng che
    /// một phần. Dùng cho văn bản *hiện ra* cho người đọc (Copilot), không dùng cho văn bản ghi
    /// lại vào trang của chính người dùng.
    pub async fn send_guarded(
        &self,
        session: &mut ShieldSession,
        task: Task,
        text: &str,
    ) -> Result<Completion, GatewayError> {
        self.call(session, task, text, true).await
    }

    async fn call(
        &self,
        session: &mut ShieldSession,
        task: Task,
        text: &str,
        guarded: bool,
    ) -> Result<Completion, GatewayError> {
        let masked = self.shield.mask(session, text)?;
        let prompt = SealedPrompt::seal(masked.clone(), task);

        self.bytes_sent
            .fetch_add(prompt.masked_text().len() as u64, Ordering::SeqCst);
        self.calls_sent.fetch_add(1, Ordering::SeqCst);

        let reply = match tokio::time::timeout(self.timeout, self.provider.complete(prompt)).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(error)) => return Err(GatewayError::Provider(error)),
            Err(_) => return Err(GatewayError::Timeout(self.timeout)),
        };

        let reply = reply.into_masked_text();
        let (text, withheld) = if guarded {
            session.restore_guarded(&reply)?
        } else {
            (self.shield.restore(session, &reply)?, BTreeSet::new())
        };
        Ok(Completion {
            text,
            prompt_sent: masked,
            withheld,
        })
    }
}
