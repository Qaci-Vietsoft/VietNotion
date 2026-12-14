//! Phân loại từ tố cho khối mã. Phần tô màu thật nằm ở máy khách; ở đây máy chủ chỉ nhận ngôn
//! ngữ của khối, nói ngôn ngữ đó có được hỗ trợ không và chia mã thành các hạng từ tố
//! (`keyword`, `string`, `comment`, `text`) để máy khách tô theo. Nội dung mã không bị sửa.

pub struct Language {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub keywords: &'static [&'static str],
    pub line_comment: &'static str,
    pub block_comment: Option<(&'static str, &'static str)>,
    pub quotes: &'static [char],
}

pub const LANGUAGES: &[Language] = &[
    Language {
        name: "rust",
        aliases: &["rs"],
        keywords: &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
            "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
            "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait",
            "true", "type", "unsafe", "use", "where", "while",
        ],
        line_comment: "//",
        block_comment: Some(("/*", "*/")),
        quotes: &['"'],
    },
    Language {
        name: "python",
        aliases: &["py"],
        keywords: &[
            "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
            "elif", "else", "except", "False", "finally", "for", "from", "global", "if", "import",
            "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return",
            "True", "try", "while", "with", "yield",
        ],
        line_comment: "#",
        block_comment: None,
        quotes: &['"', '\''],
    },
    Language {
        name: "javascript",
        aliases: &["js", "typescript", "ts"],
        keywords: &[
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "default",
            "delete",
            "do",
            "else",
            "export",
            "extends",
            "false",
            "finally",
            "for",
            "function",
            "if",
            "import",
            "in",
            "instanceof",
            "let",
            "new",
            "null",
            "return",
            "super",
            "switch",
            "this",
            "throw",
            "true",
            "try",
            "typeof",
            "var",
            "void",
            "while",
            "yield",
        ],
        line_comment: "//",
        block_comment: Some(("/*", "*/")),
        quotes: &['"', '\'', '`'],
    },
    Language {
        name: "sql",
        aliases: &["postgres", "postgresql"],
        keywords: &[
            "and", "as", "by", "create", "delete", "from", "group", "insert", "into", "join",
            "limit", "not", "null", "on", "or", "order", "select", "set", "table", "update",
            "values", "where", "with",
        ],
        line_comment: "--",
        block_comment: Some(("/*", "*/")),
        quotes: &['\''],
    },
];

#[derive(Debug, PartialEq, Eq)]
pub struct Token {
    pub class: &'static str,
    pub text: String,
}

/// Ngôn ngữ của khối, nhận cả tên viết tắt và chữ hoa.
pub fn resolve(language: &str) -> Option<&'static Language> {
    let wanted = language.trim().to_lowercase();
    LANGUAGES
        .iter()
        .find(|lang| lang.name == wanted || lang.aliases.contains(&wanted.as_str()))
}

fn matches_at(chars: &[char], index: usize, needle: &str) -> bool {
    needle
        .chars()
        .enumerate()
        .all(|(offset, expected)| chars.get(index + offset) == Some(&expected))
}

/// Chia mã thành từ tố. Ngôn ngữ không nhận ra thì trả về đúng một từ tố chữ thuần, giữ nguyên
/// xuống dòng và khoảng trắng, chứ không báo lỗi.
pub fn tokens(language: &str, source: &str) -> Vec<Token> {
    let Some(lang) = resolve(language) else {
        return vec![Token {
            class: "text",
            text: source.to_string(),
        }];
    };
    let chars: Vec<char> = source.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < chars.len() {
        if matches_at(&chars, index, lang.line_comment) {
            let text: String = chars[index..]
                .iter()
                .take_while(|&&c| c != '\n')
                .copied()
                .collect();
            index += text.chars().count();
            push(&mut out, &mut plain, "comment", text);
            continue;
        }
        if let Some((open, close)) = lang.block_comment {
            if matches_at(&chars, index, open) {
                let start = index;
                index += open.chars().count();
                while index < chars.len() && !matches_at(&chars, index, close) {
                    index += 1;
                }
                index = (index + close.chars().count()).min(chars.len());
                let text: String = chars[start..index].iter().collect();
                push(&mut out, &mut plain, "comment", text);
                continue;
            }
        }
        if lang.quotes.contains(&chars[index]) {
            let quote = chars[index];
            let start = index;
            index += 1;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index += 2;
                    continue;
                }
                if chars[index] == quote {
                    index += 1;
                    break;
                }
                index += 1;
            }
            index = index.min(chars.len());
            let text: String = chars[start..index].iter().collect();
            push(&mut out, &mut plain, "string", text);
            continue;
        }
        if chars[index].is_alphabetic() || chars[index] == '_' {
            let word: String = chars[index..]
                .iter()
                .take_while(|c| c.is_alphanumeric() || **c == '_')
                .collect();
            index += word.chars().count();
            if lang.keywords.contains(&word.as_str()) {
                push(&mut out, &mut plain, "keyword", word);
            } else {
                plain.push_str(&word);
            }
            continue;
        }
        plain.push(chars[index]);
        index += 1;
    }
    flush(&mut out, &mut plain);
    out
}

fn push(out: &mut Vec<Token>, plain: &mut String, class: &'static str, text: String) {
    flush(out, plain);
    out.push(Token { class, text });
}

fn flush(out: &mut Vec<Token>, plain: &mut String) {
    if !plain.is_empty() {
        out.push(Token {
            class: "text",
            text: std::mem::take(plain),
        });
    }
}

/// Nối lại nguyên văn từ các từ tố: dùng để chắc rằng việc chia từ tố không sửa nội dung.
pub fn joined(tokens: &[Token]) -> String {
    tokens.iter().map(|token| token.text.as_str()).collect()
}
