//! Cửa duy nhất để gọi mô hình ngôn ngữ trong VietNotion.
//!
//! Bất biến của sản phẩm: **không văn bản nào tới được mô hình ngôn ngữ mà chưa qua lớp
//! che định danh**, và khi lớp che hỏng thì yêu cầu chết chứ không đi tiếp. Crate này
//! biến bất biến đó thành một bảo đảm của trình biên dịch:
//!
//! * [`ModelProvider::complete`] chỉ nhận [`SealedPrompt`];
//! * `SealedPrompt` không có hàm tạo công khai — chỉ [`Gateway::send`] niêm phong được
//!   một lời nhắc, và chỉ sau khi `PiiShield::mask` trả về thành công;
//! * [`ModelReply`] chỉ cho gateway đọc lại văn bản, nên đầu ra buộc phải đi qua bước
//!   khôi phục chỗ giữ.
//!
//! Vì vậy, mã ở nơi khác trong workspace **không biên dịch được** nếu thử gọi mô hình
//! trực tiếp. `tests/no_bypass.rs` canh thêm phần còn lại: rằng trong chính crate này
//! cũng chỉ có một chỗ niêm phong và một chỗ gọi mô hình.

mod cli_model;
mod fake;
mod gateway;
mod hosted_model;
mod local_model;
mod provider;
mod sealed;

pub use cli_model::{CliModelProvider, CliTool};
pub use fake::{DeterministicFakeProvider, NOT_FOUND};
pub use gateway::{Completion, Gateway, GatewayError};
pub use hosted_model::{HostedModelProvider, HostedVendor};
pub use local_model::LocalModelProvider;
pub use provider::{ModelProvider, ProviderError, RealModelProvider};
pub use sealed::{ModelReply, SealedPrompt, Task};
