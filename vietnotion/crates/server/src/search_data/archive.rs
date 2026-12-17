//! Mở tệp nén một cách phòng vệ.
//!
//! Tệp nhập là tệp người ngoài gửi tới, nên bộ mở này coi mọi tệp nén là độc hại cho tới khi
//! kiểm xong **toàn bộ** mục lục:
//!
//! - đường dẫn thoát ra ngoài thư mục giải nén (`../`, đường dẫn tuyệt đối, tên ổ đĩa Windows),
//! - liên kết tượng trưng,
//! - số mục hoặc kích thước sau giải nén vượt giới hạn (tệp nén giãn nở — "zip bomb").
//!
//! Gặp bất kỳ điều nào trong số đó thì **cả tệp** bị từ chối: hàm trả lỗi trước khi trả về mục
//! nào, nên không có nội dung nửa vời nào đi tiếp vào hệ thống. Không mục nào được ghi ra đĩa ở
//! bất kỳ bước nào — mọi thứ đọc từ bộ nhớ.

use std::io::{Cursor, Read};

/// Số mục tối đa trong một tệp nén.
pub const MAX_ENTRIES: usize = 5_000;

/// Tổng kích thước tối đa sau khi giải nén.
pub const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;

/// Một mục đã mở, nằm trong bộ nhớ.
pub struct ArchiveEntry {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ArchiveError {
    /// Không đọc được mục lục: tệp hỏng hoặc không phải tệp nén.
    NotAnArchive,
    /// Có mục trỏ ra ngoài thư mục đích.
    PathEscapesDirectory(String),
    /// Có liên kết tượng trưng.
    SymbolicLink(String),
    /// Giải nén ra vượt giới hạn đã định.
    TooLarge { limit: u64 },
    /// Quá nhiều mục.
    TooManyEntries { limit: usize },
}

impl ArchiveError {
    pub fn reason(&self) -> String {
        match self {
            Self::NotAnArchive => "Tệp nén không đọc được".to_string(),
            Self::PathEscapesDirectory(name) => {
                format!("Mục \"{name}\" có đường dẫn trỏ ra ngoài thư mục đích")
            }
            Self::SymbolicLink(name) => format!("Mục \"{name}\" là liên kết tượng trưng"),
            Self::TooLarge { limit } => {
                format!("Tệp nén giải nén ra vượt giới hạn {limit} byte")
            }
            Self::TooManyEntries { limit } => {
                format!("Tệp nén có nhiều hơn {limit} mục")
            }
        }
    }
}

/// Đúng hay không: tên mục nằm gọn trong thư mục giải nén.
///
/// Kiểm tay thay vì chỉ tin `ZipFile::enclosed_name`, vì đây là chỗ đặc tả đòi từ chối rõ ràng.
fn escapes_directory(name: &str) -> bool {
    let name = name.replace('\\', "/");
    name.starts_with('/')
        || name.split('/').any(|part| part == "..")
        || name.chars().nth(1) == Some(':')
}

/// Mở toàn bộ tệp nén trong bộ nhớ sau khi đã kiểm hết mục lục.
pub fn open(bytes: &[u8]) -> Result<Vec<ArchiveEntry>, ArchiveError> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| ArchiveError::NotAnArchive)?;
    if archive.len() > MAX_ENTRIES {
        return Err(ArchiveError::TooManyEntries { limit: MAX_ENTRIES });
    }

    // Vòng một chỉ đọc mục lục: chặn đường dẫn thoát, liên kết tượng trưng và kích thước đã
    // khai, trước khi giải nén một byte nào.
    let mut declared: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|_| ArchiveError::NotAnArchive)?;
        let name = entry
            .name()
            .map_err(|_| ArchiveError::NotAnArchive)?
            .to_string();
        if escapes_directory(&name) {
            return Err(ArchiveError::PathEscapesDirectory(name));
        }
        if entry.enclosed_name().is_none() && !name.ends_with('/') {
            return Err(ArchiveError::PathEscapesDirectory(name));
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(ArchiveError::SymbolicLink(name));
        }
        declared = declared.saturating_add(entry.size());
        if declared > MAX_TOTAL_BYTES {
            return Err(ArchiveError::TooLarge {
                limit: MAX_TOTAL_BYTES,
            });
        }
    }

    // Vòng hai mới giải nén, và vẫn đếm lại từng byte thật: kích thước khai trong mục lục có
    // thể nói dối, nên việc đọc bị cắt ngay khi vượt giới hạn.
    let mut entries = Vec::new();
    let mut unpacked: u64 = 0;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| ArchiveError::NotAnArchive)?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|_| ArchiveError::NotAnArchive)?
            .to_string();
        let remaining = MAX_TOTAL_BYTES - unpacked;
        let mut bytes = Vec::new();
        let read = entry
            .by_ref()
            .take(remaining + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ArchiveError::NotAnArchive)? as u64;
        if read > remaining {
            return Err(ArchiveError::TooLarge {
                limit: MAX_TOTAL_BYTES,
            });
        }
        unpacked += read;
        entries.push(ArchiveEntry {
            name: entry_name,
            bytes,
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_leave_the_target_directory_are_recognised() {
        for name in [
            "../ngoai.md",
            "a/../../ngoai.md",
            "/etc/passwd",
            "C:/Windows/system.ini",
            "a\\..\\..\\ngoai.md",
        ] {
            assert!(escapes_directory(name), "{name}");
        }
        for name in ["a/b.md", "a/..b/c.md", "binh-thuong.md"] {
            assert!(!escapes_directory(name), "{name}");
        }
    }

    #[test]
    fn a_file_that_is_not_an_archive_is_refused() {
        assert!(matches!(
            open(b"khong phai zip"),
            Err(ArchiveError::NotAnArchive)
        ));
    }
}
