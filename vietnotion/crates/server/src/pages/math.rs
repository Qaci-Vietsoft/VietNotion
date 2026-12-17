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
                "right" if braces.pop() != Some('(') => {
                    return Err("\\right không có \\left tương ứng".into())
                }
                _ => {}
            }
            continue;
        }
        match current {
            '{' => braces.push('{'),
            '}' if braces.pop() != Some('{') => return Err("Dấu } không có { tương ứng".into()),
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

/// Công thức thành MathML để bản xuất HTML tự hiện đúng công thức mà không cần script hay phông
/// ngoài (trình duyệt hiện đại dựng MathML sẵn). `Err` khi LaTeX không dựng được.
pub fn to_mathml(latex: &str) -> Result<String, String> {
    validate(latex)?;
    latex2mathml::latex_to_mathml(latex, latex2mathml::DisplayStyle::Block)
        .map_err(|error| error.to_string())
}

/// Công thức thành chữ Unicode đọc được cho bản xuất PDF (PDF của VietNotion là chữ nhúng phông
/// DejaVu, không dựng được công thức bằng hình): `\frac{a}{b}` → `(a)/(b)`, `x^2` → `x²`,
/// `\alpha` → `α`, `\sqrt{x}` → `√(x)`. Lệnh không biết thì giữ lại tên lệnh, không mất chữ.
pub fn to_text(latex: &str) -> String {
    let chars: Vec<char> = latex.chars().collect();
    let mut index = 0;
    let text = convert(&chars, &mut index, false);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Đọc một đối số: `{...}` hoặc đúng một ký tự/lệnh.
fn argument(chars: &[char], index: &mut usize) -> String {
    while chars.get(*index).is_some_and(|c| c.is_whitespace()) {
        *index += 1;
    }
    match chars.get(*index) {
        Some('{') => {
            *index += 1;
            convert(chars, index, true)
        }
        Some('\\') => {
            let start = *index;
            *index += 1;
            while chars.get(*index).is_some_and(|c| c.is_ascii_alphabetic()) {
                *index += 1;
            }
            if *index == start + 1 && *index < chars.len() {
                *index += 1;
            }
            let mut sub = 0;
            convert(&chars[start..*index], &mut sub, false)
        }
        Some(&c) => {
            *index += 1;
            c.to_string()
        }
        None => String::new(),
    }
}

fn convert(chars: &[char], index: &mut usize, until_brace: bool) -> String {
    let mut out = String::new();
    while let Some(&current) = chars.get(*index) {
        *index += 1;
        match current {
            '}' if until_brace => return out,
            '{' | '}' => {}
            '^' | '_' => {
                let arg = argument(chars, index);
                let sup = current == '^';
                match script(&arg, sup) {
                    Some(mapped) => out.push_str(&mapped),
                    None if arg.chars().count() == 1 => {
                        out.push(current);
                        out.push_str(&arg);
                    }
                    None => out.push_str(&format!("{current}({arg})")),
                }
            }
            '\\' => {
                let command: String = chars[*index..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .collect();
                if command.is_empty() {
                    // Ký tự được thoát (`\{`, `\%`) hoặc `\\` xuống dòng.
                    match chars.get(*index) {
                        Some('\\') => out.push(' '),
                        Some(',' | ';' | ':' | '!' | ' ') => out.push(' '),
                        Some(&c) => out.push(c),
                        None => {}
                    }
                    *index += 1;
                    continue;
                }
                *index += command.chars().count();
                match command.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let top = argument(chars, index);
                        let bottom = argument(chars, index);
                        out.push_str(&format!("({top})/({bottom})"));
                    }
                    "sqrt" => {
                        let arg = argument(chars, index);
                        out.push_str(&format!("√({arg})"));
                    }
                    "text" | "mathrm" | "mathbf" | "mathit" | "mathbb" | "mathcal"
                    | "operatorname" | "boldsymbol" | "mathsf" | "mathtt" => {
                        out.push_str(&argument(chars, index))
                    }
                    "left" | "right" | "displaystyle" | "textstyle" | "limits" | "nolimits"
                    | "begin" | "end" => {
                        if matches!(command.as_str(), "begin" | "end") {
                            // Bỏ tên môi trường `{matrix}`.
                            let _ = argument(chars, index);
                        } else if matches!(command.as_str(), "left" | "right")
                            && chars.get(*index) == Some(&'.')
                        {
                            *index += 1;
                        }
                    }
                    name => match symbol(name) {
                        Some(mapped) => {
                            out.push_str(mapped);
                        }
                        None => out.push_str(name),
                    },
                }
            }
            '&' => out.push_str("  "),
            c => out.push(c),
        }
    }
    out
}

/// Chỉ số trên/dưới bằng ký tự Unicode; `None` khi có ký tự không có dạng chỉ số.
fn script(text: &str, sup: bool) -> Option<String> {
    const SUP: &str = "0123456789+-=()ni";
    const SUP_TO: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ";
    const SUB: &str = "0123456789+-=()aeoxn";
    const SUB_TO: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₒₓₙ";
    let (from, to) = if sup { (SUP, SUP_TO) } else { (SUB, SUB_TO) };
    let to: Vec<char> = to.chars().collect();
    text.chars()
        .map(|c| from.chars().position(|f| f == c).map(|at| to[at]))
        .collect()
}

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" | "vartheta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "oint" => "∮",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "propto" => "∝",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "supset" => "⊃",
        "cup" => "∪",
        "cap" => "∩",
        "emptyset" => "∅",
        "forall" => "∀",
        "exists" => "∃",
        "neg" => "¬",
        "land" => "∧",
        "lor" => "∨",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "Rightarrow" => "⇒",
        "Leftarrow" => "⇐",
        "leftrightarrow" => "↔",
        "Leftrightarrow" => "⇔",
        "mapsto" => "↦",
        "ldots" | "dots" | "cdots" => "…",
        "angle" => "∠",
        "degree" => "°",
        "prime" => "′",
        "lim" => "lim",
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "log" => "log",
        "ln" => "ln",
        "exp" => "exp",
        "max" => "max",
        "min" => "min",
        _ => return None,
    })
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
    #[test]
    fn mathml_is_produced_for_valid_latex_and_refused_for_broken_latex() {
        let mathml = super::to_mathml(r"\frac{a}{b} + x^2").unwrap();
        assert!(mathml.contains("<math"), "{mathml}");
        assert!(mathml.contains("<mfrac"), "{mathml}");
        assert!(super::to_mathml(r"\frac{a}{b").is_err());
    }

    #[test]
    fn plain_text_turns_latex_into_readable_unicode() {
        assert_eq!(super::to_text(r"E = mc^2"), "E = mc²");
        assert_eq!(super::to_text(r"\frac{a+b}{2}"), "(a+b)/(2)");
        assert_eq!(super::to_text(r"\sqrt{x}"), "√(x)");
        assert_eq!(super::to_text(r"\alpha_1 + \beta"), "α₁ + β");
        assert_eq!(super::to_text(r"x^{n+1}"), "xⁿ⁺¹");
        assert_eq!(super::to_text(r"\sum_{i=1}^{n} i"), "∑_(i=1)ⁿ i");
    }
}
