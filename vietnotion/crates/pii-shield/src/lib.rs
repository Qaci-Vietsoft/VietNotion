//! Lớp che định danh cá nhân (`pii-shield`) đứng trước mọi lần gọi mô hình ngôn ngữ.

pub mod dataset;
pub mod error;
pub mod guard;
pub mod eval;
pub mod kind;
pub mod matched;
mod patterns;
mod recognizers;
pub mod session;
pub mod shield;
pub mod uncertain;

pub use error::ShieldError;
pub use guard::{partial, requested_kinds, Redaction};
pub use kind::PiiKind;
pub use matched::Match;
pub use session::ShieldSession;
pub use shield::PiiShield;
pub use uncertain::{LocalSpanModel, NoopUncertainRecognizer, UncertainRecognizer};
