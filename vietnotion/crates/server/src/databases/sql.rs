//! Dựng câu lệnh SQL có tham số. Mọi giá trị do người dùng gửi lên chỉ vào câu lệnh qua
//! `$n` của sqlx; phần chữ của câu lệnh chỉ gồm chuỗi hằng và số thứ tự tham số.

use serde_json::Value;
use sqlx::postgres::PgArguments;
use sqlx::query::{Query, QueryScalar};
use sqlx::Postgres;

#[derive(Clone, Debug)]
pub enum Bind {
    Int(i64),
    Text(String),
    MaybeText(Option<String>),
    Json(Value),
    Ints(Vec<i64>),
}

/// Bộ dựng câu lệnh: `text` lớn dần, `binds` giữ đúng thứ tự `$1..$n`.
#[derive(Default)]
pub struct Builder {
    pub text: String,
    binds: Vec<Bind>,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Thêm một tham số và trả về `$n` để ghép vào câu lệnh.
    pub fn bind(&mut self, value: Bind) -> String {
        self.binds.push(value);
        format!("${}", self.binds.len())
    }

    pub fn int(&mut self, value: i64) -> String {
        self.bind(Bind::Int(value))
    }

    pub fn text(&mut self, value: impl Into<String>) -> String {
        self.bind(Bind::Text(value.into()))
    }

    pub fn push(&mut self, fragment: &str) {
        self.text.push_str(fragment);
    }

    pub fn binds(&self) -> &[Bind] {
        &self.binds
    }

    pub fn scalar<O>(&self) -> QueryScalar<'_, Postgres, O, PgArguments>
    where
        (O,): for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
    {
        apply_scalar(sqlx::query_scalar(&self.text), &self.binds)
    }

    pub fn query(&self) -> Query<'_, Postgres, PgArguments> {
        let mut query = sqlx::query(&self.text);
        for value in &self.binds {
            query = match value {
                Bind::Int(number) => query.bind(*number),
                Bind::Text(text) => query.bind(text.clone()),
                Bind::MaybeText(text) => query.bind(text.clone()),
                Bind::Json(json) => query.bind(json.clone()),
                Bind::Ints(numbers) => query.bind(numbers.clone()),
            };
        }
        query
    }
}

fn apply_scalar<'q, O>(
    mut query: QueryScalar<'q, Postgres, O, PgArguments>,
    binds: &[Bind],
) -> QueryScalar<'q, Postgres, O, PgArguments>
where
    (O,): for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    for value in binds {
        query = match value {
            Bind::Int(number) => query.bind(*number),
            Bind::Text(text) => query.bind(text.clone()),
            Bind::MaybeText(text) => query.bind(text.clone()),
            Bind::Json(json) => query.bind(json.clone()),
            Bind::Ints(numbers) => query.bind(numbers.clone()),
        };
    }
    query
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_numbered_in_the_order_values_are_added() {
        let mut builder = Builder::new();
        assert_eq!(builder.int(7), "$1");
        assert_eq!(builder.text("Đang làm"), "$2");
        assert_eq!(builder.binds().len(), 2);
    }

    #[test]
    fn user_supplied_text_never_reaches_the_statement_body() {
        let mut builder = Builder::new();
        let placeholder = builder.text("'; DROP TABLE pages; --");
        builder.push(&format!("SELECT {placeholder}"));
        assert_eq!(builder.text, "SELECT $1");
        assert!(!builder.text.contains("DROP"));
    }
}
