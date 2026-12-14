//! Dựng hình PlantUML ở một tiến trình riêng, có hạn thời gian.
//!
//! PlantUML cần Java, giấy phép của nó không cho đóng gói kèm sản phẩm (xem `renderers.json`),
//! và một sơ đồ dựng lâu có thể giữ một luồng rất lâu. Ba lý do đó dẫn tới cùng một cách làm:
//! máy chủ **không** nhúng PlantUML mà gọi một lệnh bên ngoài do quản trị viên cấu hình, trong
//! một tiến trình con riêng. Quá hạn thì tiến trình con bị giết, máy chủ chính chỉ mất đúng
//! yêu cầu đó.
//!
//! Cấu hình qua biến môi trường:
//!
//! * `VIETNOTION_PLANTUML_CMD` — lệnh đọc sơ đồ ở đầu vào chuẩn và in SVG ra đầu ra chuẩn,
//!   ví dụ `plantuml -tsvg -pipe`. Không đặt thì khối PlantUML báo chưa được cấu hình.
//! * `VIETNOTION_PLANTUML_TIMEOUT_MS` — hạn thời gian mỗi lần dựng, mặc định 5000 ms.

use std::{process::Stdio, time::Duration};

use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

/// Hạn thời gian mặc định cho một lần dựng hình.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(5_000);

#[derive(Debug, PartialEq, Eq)]
pub enum RenderError {
    /// Không có `VIETNOTION_PLANTUML_CMD`: bản cài này chưa trỏ tới PlantUML nào.
    NotConfigured,
    /// Quá hạn; tiến trình con đã bị giết trước khi hàm trả về.
    Timeout(Duration),
    /// PlantUML chạy xong nhưng báo lỗi, hoặc không khởi động được.
    Failed(String),
}

impl RenderError {
    /// Câu hiện ngay tại khối cho người dùng.
    pub fn message(&self) -> String {
        match self {
            Self::NotConfigured => {
                "Bản cài này chưa cấu hình PlantUML; sơ đồ hiện nguyên văn chữ".into()
            }
            Self::Timeout(limit) => format!(
                "Dựng hình PlantUML quá hạn {} ms và đã bị dừng",
                limit.as_millis()
            ),
            Self::Failed(reason) => format!("PlantUML báo lỗi: {reason}"),
        }
    }
}

/// Một bộ dựng PlantUML: lệnh để chạy và hạn thời gian.
pub struct Renderer {
    program: String,
    args: Vec<String>,
    limit: Duration,
}

impl Renderer {
    /// Đọc cấu hình từ biến môi trường. `None` khi chưa cấu hình lệnh nào.
    pub fn from_env() -> Option<Self> {
        let command = std::env::var("VIETNOTION_PLANTUML_CMD").ok()?;
        let limit = std::env::var("VIETNOTION_PLANTUML_TIMEOUT_MS")
            .ok()
            .and_then(|raw| raw.parse().ok())
            .map_or(DEFAULT_TIMEOUT, Duration::from_millis);
        Self::from_command(&command, limit)
    }

    /// Dựng từ một dòng lệnh đã tách theo khoảng trắng.
    pub fn from_command(command: &str, limit: Duration) -> Option<Self> {
        let mut parts = command.split_whitespace().map(str::to_string);
        let program = parts.next()?;
        Some(Self {
            program,
            args: parts.collect(),
            limit,
        })
    }

    /// Thêm một tham số nguyên vẹn, kể cả khi nó có khoảng trắng (một đoạn script chẳng hạn).
    /// [`from_command`](Self::from_command) tách theo khoảng trắng nên không nhận được loại
    /// tham số này.
    pub fn with_arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn limit(&self) -> Duration {
        self.limit
    }

    /// Dựng một sơ đồ thành SVG.
    ///
    /// Sơ đồ đi vào đầu vào chuẩn của tiến trình con, nên nội dung không bao giờ nằm trên
    /// dòng lệnh (dòng lệnh thì mọi tiến trình khác trên máy đều đọc được).
    pub async fn render(&self, source: &str) -> Result<String, RenderError> {
        let mut child = Command::new(&self.program)
            .args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| RenderError::Failed(format!("không chạy được lệnh: {error}")))?;

        if let Some(mut stdin) = child.stdin.take() {
            // Lỗi ghi ở đây thường chỉ nghĩa là tiến trình con đã đóng đầu vào; để phần đọc
            // kết quả bên dưới nói ra lý do thật.
            let _ = stdin.write_all(source.as_bytes()).await;
            let _ = stdin.shutdown().await;
        }

        match timeout(self.limit, child.wait_with_output()).await {
            Err(_elapsed) => Err(RenderError::Timeout(self.limit)),
            Ok(Err(error)) => Err(RenderError::Failed(error.to_string())),
            Ok(Ok(output)) if output.status.success() => {
                Ok(String::from_utf8_lossy(&output.stdout).into_owned())
            }
            Ok(Ok(output)) => {
                let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                Err(RenderError::Failed(if reason.is_empty() {
                    format!("kết thúc với mã {}", output.status)
                } else {
                    reason
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_renderer_returns_what_the_command_prints() {
        let renderer = Renderer::from_command("/bin/cat", Duration::from_millis(2_000)).unwrap();
        let out = renderer
            .render("@startuml\nAlice -> Bob\n@enduml")
            .await
            .unwrap();
        assert!(out.contains("Alice -> Bob"));
    }

    #[tokio::test]
    async fn a_command_that_fails_reports_its_error_output() {
        let renderer = Renderer::from_command(
            "/bin/sh -c exit_1_with_message",
            Duration::from_millis(2_000),
        )
        .unwrap();
        let error = renderer.render("@startuml\n@enduml").await.unwrap_err();
        assert!(matches!(error, RenderError::Failed(_)), "{error:?}");
    }

    #[test]
    fn an_unconfigured_renderer_says_so_in_vietnamese() {
        assert!(RenderError::NotConfigured
            .message()
            .contains("chưa cấu hình"));
    }
}
