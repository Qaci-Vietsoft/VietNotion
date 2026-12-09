use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Debug)]
pub enum ApiError {
    Unavailable,
    Unauthorized,
    Forbidden,
    NotFound,
    InvalidInput,
    /// Từ chối kèm lý do nêu rõ cho người dùng (giới hạn tệp, chu trình trong cây, địa chỉ nội bộ).
    Rejected(String),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // Từ chối kèm lý do: giữ nguyên lời giải thích cho người dùng thay vì một câu chung.
        if let Self::Rejected(reason) = self {
            return (StatusCode::UNPROCESSABLE_ENTITY, reason).into_response();
        }
        match self {
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Dịch vụ chưa được cấu hình",
            ),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "Cần đăng nhập"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Không đủ quyền"),
            Self::NotFound => (StatusCode::NOT_FOUND, "Không tìm thấy"),
            Self::InvalidInput => (StatusCode::BAD_REQUEST, "Dữ liệu không hợp lệ"),
            Self::Database(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Lỗi cơ sở dữ liệu"),
            Self::Rejected(_) => unreachable!("đã xử lý ở trên"),
        }
        .into_response()
    }
}
