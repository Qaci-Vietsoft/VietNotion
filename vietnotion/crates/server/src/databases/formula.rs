//! Công thức của cột tính toán: một ngôn ngữ biểu thức nhỏ, không chạy mã tuỳ ý.
//!
//! Cú pháp gần Notion: số, chữ trong ngoặc kép, `true`/`false`, `prop("Tên cột")` để lấy giá trị
//! một cột, toán tử `+ - * / %`, so sánh `== != < <= > >=`, logic `and or not`, và các hàm
//! `if round floor ceil abs min max concat length upper lower contains empty days`.
//!
//! Bộ phân tích là đệ quy xuống có giới hạn độ sâu và độ dài, nên một công thức độc hại không làm
//! tràn ngăn xếp hay chạy vô hạn: không có vòng lặp, không có đệ quy do người dùng định nghĩa.

use std::collections::HashSet;

pub const MAX_LEN: usize = 1_000;
const MAX_DEPTH: usize = 48;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Num(f64),
    Str(String),
    Bool(bool),
    Empty,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Prop(String),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Str(String),
    Ident(String),
    Sym(&'static str),
}

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            tokens.push(Token::Num(text.parse().map_err(|_| format!("số không hợp lệ: {text}"))?));
        } else if c == '"' {
            i += 1;
            let mut text = String::new();
            loop {
                match chars.get(i) {
                    None => return Err("chuỗi chưa đóng ngoặc kép".into()),
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some('\\') if matches!(chars.get(i + 1), Some('"' | '\\')) => {
                        text.push(chars[i + 1]);
                        i += 2;
                    }
                    Some(other) => {
                        text.push(*other);
                        i += 1;
                    }
                }
            }
            tokens.push(Token::Str(text));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push(Token::Ident(chars[start..i].iter().collect::<String>().to_lowercase()));
        } else {
            let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
            let sym = match two.as_str() {
                "==" => Some("=="),
                "!=" => Some("!="),
                "<=" => Some("<="),
                ">=" => Some(">="),
                "&&" => Some("&&"),
                "||" => Some("||"),
                _ => None,
            };
            if let Some(sym) = sym {
                tokens.push(Token::Sym(sym));
                i += 2;
                continue;
            }
            let sym = match c {
                '+' => "+",
                '-' => "-",
                '*' => "*",
                '/' => "/",
                '%' => "%",
                '<' => "<",
                '>' => ">",
                '!' => "!",
                '(' => "(",
                ')' => ")",
                ',' => ",",
                other => return Err(format!("ký tự không hiểu: {other}")),
            };
            tokens.push(Token::Sym(sym));
            i += 1;
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }
    fn eat_sym(&mut self, sym: &str) -> bool {
        if matches!(self.peek(), Some(Token::Sym(s)) if *s == sym) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn eat_word(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Some(Token::Ident(w)) if w == word) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn descend(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("công thức lồng quá sâu".into());
        }
        Ok(())
    }

    fn or(&mut self) -> Result<Expr, String> {
        let mut left = self.and()?;
        while self.eat_sym("||") || self.eat_word("or") {
            left = Expr::Bin(Op::Or, Box::new(left), Box::new(self.and()?));
        }
        Ok(left)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut left = self.cmp()?;
        while self.eat_sym("&&") || self.eat_word("and") {
            left = Expr::Bin(Op::And, Box::new(left), Box::new(self.cmp()?));
        }
        Ok(left)
    }
    fn cmp(&mut self) -> Result<Expr, String> {
        let left = self.add()?;
        for (sym, op) in [
            ("==", Op::Eq),
            ("!=", Op::Ne),
            ("<=", Op::Le),
            (">=", Op::Ge),
            ("<", Op::Lt),
            (">", Op::Gt),
        ] {
            if self.eat_sym(sym) {
                return Ok(Expr::Bin(op, Box::new(left), Box::new(self.add()?)));
            }
        }
        Ok(left)
    }
    fn add(&mut self) -> Result<Expr, String> {
        let mut left = self.mul()?;
        loop {
            let op = if self.eat_sym("+") {
                Op::Add
            } else if self.eat_sym("-") {
                Op::Sub
            } else {
                return Ok(left);
            };
            left = Expr::Bin(op, Box::new(left), Box::new(self.mul()?));
        }
    }
    fn mul(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        loop {
            let op = if self.eat_sym("*") {
                Op::Mul
            } else if self.eat_sym("/") {
                Op::Div
            } else if self.eat_sym("%") {
                Op::Rem
            } else {
                return Ok(left);
            };
            left = Expr::Bin(op, Box::new(left), Box::new(self.unary()?));
        }
    }
    fn unary(&mut self) -> Result<Expr, String> {
        self.descend()?;
        let result = if self.eat_sym("-") {
            Expr::Neg(Box::new(self.unary()?))
        } else if self.eat_sym("!") || self.eat_word("not") {
            Expr::Not(Box::new(self.unary()?))
        } else {
            self.primary()?
        };
        self.depth -= 1;
        Ok(result)
    }
    fn primary(&mut self) -> Result<Expr, String> {
        match self.peek().cloned() {
            Some(Token::Num(n)) => {
                self.at += 1;
                Ok(Expr::Num(n))
            }
            Some(Token::Str(s)) => {
                self.at += 1;
                Ok(Expr::Str(s))
            }
            Some(Token::Sym("(")) => {
                self.at += 1;
                self.descend()?;
                let inner = self.or()?;
                self.depth -= 1;
                if !self.eat_sym(")") {
                    return Err("thiếu dấu )".into());
                }
                Ok(inner)
            }
            Some(Token::Ident(word)) => {
                self.at += 1;
                match word.as_str() {
                    "true" => return Ok(Expr::Bool(true)),
                    "false" => return Ok(Expr::Bool(false)),
                    _ => {}
                }
                if !self.eat_sym("(") {
                    return Err(format!("`{word}` không phải giá trị; gọi hàm cần dấu ( hoặc dùng prop(\"Tên cột\")"));
                }
                let mut args = Vec::new();
                if !self.eat_sym(")") {
                    loop {
                        self.descend()?;
                        args.push(self.or()?);
                        self.depth -= 1;
                        if self.eat_sym(")") {
                            break;
                        }
                        if !self.eat_sym(",") {
                            return Err("thiếu dấu , hoặc )".into());
                        }
                    }
                }
                if word == "prop" {
                    return match args.as_slice() {
                        [Expr::Str(name)] => Ok(Expr::Prop(name.clone())),
                        _ => Err("prop cần đúng một tên cột dạng chữ, ví dụ prop(\"Giá\")".into()),
                    };
                }
                if !FUNCTIONS.iter().any(|(name, _, _)| *name == word) {
                    return Err(format!("hàm không có: {word}"));
                }
                let (_, min, max) = FUNCTIONS.iter().find(|(name, _, _)| *name == word).unwrap();
                if args.len() < *min || args.len() > *max {
                    return Err(format!("hàm {word} nhận {min}–{max} tham số, đang có {}", args.len()));
                }
                Ok(Expr::Call(word, args))
            }
            Some(Token::Sym(s)) => Err(format!("không mong đợi `{s}`")),
            None => Err("công thức chưa hoàn chỉnh".into()),
        }
    }
}

/// (tên, số tham số tối thiểu, tối đa).
const FUNCTIONS: &[(&str, usize, usize)] = &[
    ("if", 3, 3),
    ("round", 1, 2),
    ("floor", 1, 1),
    ("ceil", 1, 1),
    ("abs", 1, 1),
    ("min", 1, 16),
    ("max", 1, 16),
    ("concat", 1, 16),
    ("length", 1, 1),
    ("upper", 1, 1),
    ("lower", 1, 1),
    ("contains", 2, 2),
    ("empty", 1, 1),
    ("days", 2, 2),
];

pub fn parse(source: &str) -> Result<Expr, String> {
    if source.chars().count() > MAX_LEN {
        return Err(format!("công thức dài quá {MAX_LEN} ký tự"));
    }
    let mut parser = Parser { tokens: tokenize(source)?, at: 0, depth: 0 };
    if parser.tokens.is_empty() {
        return Err("công thức trống".into());
    }
    let expr = parser.or()?;
    if parser.at != parser.tokens.len() {
        return Err("còn phần thừa sau công thức".into());
    }
    Ok(expr)
}

/// Tên các cột mà công thức đọc.
pub fn props(expr: &Expr) -> HashSet<String> {
    let mut out = HashSet::new();
    fn walk(expr: &Expr, out: &mut HashSet<String>) {
        match expr {
            Expr::Prop(name) => {
                out.insert(name.clone());
            }
            Expr::Neg(e) | Expr::Not(e) => walk(e, out),
            Expr::Bin(_, a, b) => {
                walk(a, out);
                walk(b, out);
            }
            Expr::Call(_, args) => args.iter().for_each(|a| walk(a, out)),
            _ => {}
        }
    }
    walk(expr, &mut out);
    out
}

fn num(value: &Value) -> Result<f64, String> {
    match value {
        Value::Num(n) => Ok(*n),
        Value::Empty => Ok(0.0),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::Str(s) => s.trim().parse().map_err(|_| format!("“{s}” không phải số")),
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::Str(s) => s.clone(),
        Value::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                format!("{}", *n as i64)
            } else {
                n.to_string()
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Empty => String::new(),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Num(n) => *n != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::Empty => false,
    }
}

fn day_number(text: &str) -> Option<f64> {
    let parts: Vec<i64> = text.split('-').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d] = parts[..] else { return None };
    if text.len() != 10 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Số ngày dân sự (thuật toán của Howard Hinnant), không phụ thuộc múi giờ.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) as f64)
}

fn compare(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x.partial_cmp(y),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        (Value::Empty, Value::Empty) => Some(std::cmp::Ordering::Equal),
        (Value::Empty, Value::Num(y)) => 0.0f64.partial_cmp(y),
        (Value::Num(x), Value::Empty) => x.partial_cmp(&0.0),
        (Value::Empty, Value::Str(y)) => Some("".cmp(y.as_str())),
        (Value::Str(x), Value::Empty) => Some(x.as_str().cmp("")),
        _ => None,
    }
}

/// Tính một biểu thức; `lookup` trả giá trị cột theo tên (hoặc `None` nếu không có cột đó).
pub fn eval(expr: &Expr, lookup: &dyn Fn(&str) -> Option<Value>) -> Result<Value, String> {
    use std::cmp::Ordering::*;
    Ok(match expr {
        Expr::Num(n) => Value::Num(*n),
        Expr::Str(s) => Value::Str(s.clone()),
        Expr::Bool(b) => Value::Bool(*b),
        Expr::Prop(name) => lookup(name).ok_or_else(|| format!("không có cột “{name}”"))?,
        Expr::Neg(e) => Value::Num(-num(&eval(e, lookup)?)?),
        Expr::Not(e) => Value::Bool(!truthy(&eval(e, lookup)?)),
        Expr::Bin(op, a, b) => {
            // `and`/`or` ngắn mạch: vế phải lỗi không ảnh hưởng khi vế trái đã quyết định.
            if *op == Op::And {
                let left = eval(a, lookup)?;
                return Ok(Value::Bool(truthy(&left) && truthy(&eval(b, lookup)?)));
            }
            if *op == Op::Or {
                let left = eval(a, lookup)?;
                return Ok(Value::Bool(truthy(&left) || truthy(&eval(b, lookup)?)));
            }
            let (x, y) = (eval(a, lookup)?, eval(b, lookup)?);
            match op {
                Op::Add => match (&x, &y) {
                    (Value::Str(_), _) | (_, Value::Str(_)) => Value::Str(text(&x) + &text(&y)),
                    _ => Value::Num(num(&x)? + num(&y)?),
                },
                Op::Sub => Value::Num(num(&x)? - num(&y)?),
                Op::Mul => Value::Num(num(&x)? * num(&y)?),
                Op::Div => {
                    let d = num(&y)?;
                    if d == 0.0 {
                        return Err("chia cho 0".into());
                    }
                    Value::Num(num(&x)? / d)
                }
                Op::Rem => {
                    let d = num(&y)?;
                    if d == 0.0 {
                        return Err("chia cho 0".into());
                    }
                    Value::Num(num(&x)? % d)
                }
                Op::Eq => Value::Bool(compare(&x, &y) == Some(Equal)),
                Op::Ne => Value::Bool(compare(&x, &y) != Some(Equal)),
                Op::Lt => Value::Bool(compare(&x, &y) == Some(Less)),
                Op::Le => Value::Bool(matches!(compare(&x, &y), Some(Less | Equal))),
                Op::Gt => Value::Bool(compare(&x, &y) == Some(Greater)),
                Op::Ge => Value::Bool(matches!(compare(&x, &y), Some(Greater | Equal))),
                Op::And | Op::Or => unreachable!(),
            }
        }
        Expr::Call(name, args) => {
            if name == "if" {
                // Chỉ tính nhánh được chọn.
                return if truthy(&eval(&args[0], lookup)?) { eval(&args[1], lookup) } else { eval(&args[2], lookup) };
            }
            let values = args.iter().map(|a| eval(a, lookup)).collect::<Result<Vec<_>, _>>()?;
            match name.as_str() {
                "round" => {
                    let digits = values.get(1).map(num).transpose()?.unwrap_or(0.0).clamp(0.0, 12.0);
                    let scale = 10f64.powi(digits as i32);
                    Value::Num((num(&values[0])? * scale).round() / scale)
                }
                "floor" => Value::Num(num(&values[0])?.floor()),
                "ceil" => Value::Num(num(&values[0])?.ceil()),
                "abs" => Value::Num(num(&values[0])?.abs()),
                "min" => Value::Num(values.iter().map(num).collect::<Result<Vec<_>, _>>()?.into_iter().fold(f64::INFINITY, f64::min)),
                "max" => Value::Num(values.iter().map(num).collect::<Result<Vec<_>, _>>()?.into_iter().fold(f64::NEG_INFINITY, f64::max)),
                "concat" => Value::Str(values.iter().map(text).collect()),
                "length" => Value::Num(text(&values[0]).chars().count() as f64),
                "upper" => Value::Str(text(&values[0]).to_uppercase()),
                "lower" => Value::Str(text(&values[0]).to_lowercase()),
                "contains" => Value::Bool(text(&values[0]).to_lowercase().contains(&text(&values[1]).to_lowercase())),
                "empty" => Value::Bool(matches!(&values[0], Value::Empty) || matches!(&values[0], Value::Str(s) if s.is_empty())),
                "days" => {
                    let (a, b) = (text(&values[0]), text(&values[1]));
                    match (day_number(&a), day_number(&b)) {
                        (Some(a), Some(b)) => Value::Num(a - b),
                        _ => return Err("days cần hai ngày dạng YYYY-MM-DD".into()),
                    }
                }
                other => return Err(format!("hàm không có: {other}")),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(source: &str, vars: &[(&str, Value)]) -> Result<Value, String> {
        let expr = parse(source)?;
        eval(&expr, &|name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone()))
    }

    #[test]
    fn arithmetic_follows_precedence_and_parentheses() {
        assert_eq!(run("1 + 2 * 3", &[]), Ok(Value::Num(7.0)));
        assert_eq!(run("(1 + 2) * 3", &[]), Ok(Value::Num(9.0)));
        assert_eq!(run("-2 + 10 % 4", &[]), Ok(Value::Num(0.0)));
    }

    #[test]
    fn a_formula_reads_columns_by_name_with_vietnamese_names() {
        let vars = [("Đơn giá", Value::Num(1500.0)), ("Số lượng", Value::Num(4.0))];
        assert_eq!(run("prop(\"Đơn giá\") * prop(\"Số lượng\")", &vars), Ok(Value::Num(6000.0)));
        assert!(run("prop(\"Không có\")", &vars).unwrap_err().contains("không có cột"));
    }

    #[test]
    fn empty_cells_count_as_zero_in_numbers_and_blank_in_text() {
        let vars = [("A", Value::Empty)];
        assert_eq!(run("prop(\"A\") + 5", &vars), Ok(Value::Num(5.0)));
        assert_eq!(run("concat(\"x\", prop(\"A\"), \"y\")", &vars), Ok(Value::Str("xy".into())));
        assert_eq!(run("empty(prop(\"A\"))", &vars), Ok(Value::Bool(true)));
    }

    #[test]
    fn if_only_evaluates_the_chosen_branch() {
        // Nhánh còn lại chia cho 0 nhưng không được tính tới.
        assert_eq!(run("if(1 < 2, \"ok\", 1 / 0)", &[]), Ok(Value::Str("ok".into())));
        assert!(run("1 / 0", &[]).unwrap_err().contains("chia cho 0"));
    }

    #[test]
    fn dates_subtract_to_whole_days() {
        assert_eq!(run("days(\"2026-12-14\", \"2026-12-10\")", &[]), Ok(Value::Num(4.0)));
        assert_eq!(run("days(\"2027-01-01\", \"2026-12-31\")", &[]), Ok(Value::Num(1.0)));
        assert!(run("days(\"14/12\", \"2026-12-10\")", &[]).is_err());
    }

    #[test]
    fn round_and_comparison_and_logic() {
        assert_eq!(run("round(2.456, 2)", &[]), Ok(Value::Num(2.46)));
        assert_eq!(run("1 < 2 and not (3 > 4)", &[]), Ok(Value::Bool(true)));
        assert_eq!(run("\"a\" == \"a\" or 1 / 0", &[]), Ok(Value::Bool(true)));
    }

    #[test]
    fn syntax_errors_say_what_is_wrong() {
        for bad in ["", "1 +", "foo(1)", "prop(1)", "(1", "1 2", "if(1, 2)", "\"abc", "@"] {
            assert!(parse(bad).is_err(), "{bad:?} phải bị từ chối");
        }
    }

    #[test]
    fn hostile_input_is_bounded() {
        let deep = "(".repeat(200) + "1" + &")".repeat(200);
        assert!(parse(&deep).unwrap_err().contains("quá sâu"));
        let long = "1+".repeat(600) + "1";
        assert!(parse(&long).unwrap_err().contains("dài quá"));
        let nots = "!".repeat(200) + "true";
        assert!(parse(&nots).is_err());
    }

    #[test]
    fn props_lists_every_column_the_formula_reads() {
        let expr = parse("if(prop(\"A\") > 1, prop(\"B\"), prop(\"A\") + prop(\"C\"))").unwrap();
        let mut names: Vec<_> = props(&expr).into_iter().collect();
        names.sort();
        assert_eq!(names, ["A", "B", "C"]);
    }
}
