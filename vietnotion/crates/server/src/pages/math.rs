//! Kiểm cú pháp tối thiểu cho khối công thức. Nguyên văn LaTeX luôn được giữ nguyên trong dữ
//! liệu trang: hàm này chỉ nói công thức có dựng hình được hay không để khối tự báo lỗi.

/// `Ok` khi chuỗi LaTeX cân đối và không có lệnh bỏ lửng, `Err` kèm lý do để hiện tại khối.
pub fn validate(latex: &str) -> Result<(), String> {
    if latex.trim().is_empty() {
        return Err("Khối công thức đang trống".into());
    }
    let chars: Vec<char> = latex.chars().collect();
    let mut braces: Vec<char> = Vec::new();
    let mut environments: Vec<String> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if current == '\\' {
            let command: String = chars[index + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            if command.is_empty() {
                // Dấu gạch chéo đơn phải đi kèm một ký tự được thoát.
                if index + 1 >= chars.len() {
                    return Err("Dấu \\ ở cuối công thức không có lệnh theo sau".into());
                }
                index += 2;
                continue;
            }
            index += 1 + command.chars().count();
            match command.as_str() {
                "begin" | "end" => {
                    let name = read_group(&chars, &mut index).ok_or_else(|| {
                        format!("Lệnh \\{command} thiếu tên môi trường trong cặp ngoặc nhọn")
                    })?;
                    if command == "begin" {
                        environments.push(name);
                    } else {
                        match environments.pop() {
                            Some(open) if open == name => {}
                            Some(open) => {
                                return Err(format!("\\end{{{name}}} không khớp \\begin{{{open}}}"))
                            }
                            None => return Err(format!("\\end{{{name}}} không có \\begin")),
                        }
                    }
                }
                "left" => braces.push('('),
                "right" => {
                    if braces.pop() != Some('(') {
                        return Err("\\right không có \\left tương ứng".into());
                    }
                }
                _ => {}
            }
            continue;
        }
        match current {
            '{' => braces.push('{'),
            '}' => {
                if braces.pop() != Some('{') {
                    return Err("Dấu } không có { tương ứng".into());
                }
            }
            _ => {}
        }
        index += 1;
    }
    if !braces.is_empty() {
        return Err("Còn dấu ngoặc chưa được đóng".into());
    }
    if let Some(open) = environments.pop() {
        return Err(format!("Môi trường \\begin{{{open}}} chưa được đóng"));
    }
    Ok(())
}

/// Đọc `{...}` ngay sau một lệnh, trả về phần bên trong.
fn read_group(chars: &[char], index: &mut usize) -> Option<String> {
    if chars.get(*index) != Some(&'{') {
        return None;
    }
    let mut name = String::new();
    *index += 1;
    while let Some(&current) = chars.get(*index) {
        *index += 1;
        if current == '}' {
            return Some(name);
        }
        name.push(current);
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn balanced_latex_passes_and_unbalanced_latex_reports_a_reason() {
        assert!(super::validate(r"\frac{a}{b}").is_ok());
        assert!(super::validate(r"\begin{matrix} a & b \\ c & d \end{matrix}").is_ok());
        assert!(super::validate(r"\left( \frac{1}{2} \right)").is_ok());
        for broken in [r"\frac{a}{b", r"\end{matrix}", r"a}", r"\left( x", ""] {
            assert!(super::validate(broken).is_err(), "{broken}");
        }
    }
}
