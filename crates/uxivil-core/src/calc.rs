pub const SIG: usize = 10;
pub const BIG: f64 = 1e15;
pub const SMALL: f64 = 1e-10;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Op(char),
    Open,
    Close,
}

fn normalise(input: &str) -> String {
    let has_dot = input.contains('.');
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(chars.len());
    for (i, c) in chars.iter().enumerate() {
        if *c != ',' {
            out.push(*c);
            continue;
        }
        let group = chars[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        let grouped = group == 3 && i > 0 && chars[i - 1].is_ascii_digit();
        if has_dot || grouped {
            continue;
        }
        out.push('.');
    }
    out
}

fn lex(text: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            let mut dots = 0;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                dots += usize::from(chars[i] == '.');
                i += 1;
            }
            if dots > 1 {
                return None;
            }
            out.push(Tok::Num(chars[start..i].iter().collect::<String>().parse().ok()?));
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Tok::Name(chars[start..i].iter().collect::<String>().to_lowercase()));
        } else if matches!(c, '+' | '-' | '*' | '/' | '^' | '%') {
            out.push(Tok::Op(c));
            i += 1;
        } else if c == '(' {
            out.push(Tok::Open);
            i += 1;
        } else if c == ')' {
            out.push(Tok::Close);
            i += 1;
        } else {
            return None;
        }
    }
    Some(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn eat(&mut self, want: &Tok) -> Option<()> {
        (self.peek() == Some(want)).then(|| self.at += 1)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.at += 1;
            let rhs = self.product()?;
            value = if op == '+' { value + rhs } else { value - rhs };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        while let Some(Tok::Op(op @ ('*' | '/' | '%'))) = self.peek().cloned() {
            self.at += 1;
            let rhs = self.unary()?;
            if op != '*' && rhs == 0.0 {
                return None;
            }
            value = match op {
                '*' => value * rhs,
                '/' => value / rhs,
                _ => value % rhs,
            };
        }
        Some(value)
    }

    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.at += 1;
                Some(-self.unary()?)
            }
            Some(Tok::Op('+')) => {
                self.at += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.eat(&Tok::Op('^')).is_some() {
            return Some(base.powf(self.unary()?));
        }
        Some(base)
    }

    fn atom(&mut self) -> Option<f64> {
        match self.toks.get(self.at).cloned()? {
            Tok::Num(n) => {
                self.at += 1;
                Some(n)
            }
            Tok::Open => {
                self.at += 1;
                let value = self.sum()?;
                self.eat(&Tok::Close)?;
                Some(value)
            }
            Tok::Name(name) => {
                self.at += 1;
                self.named(&name)
            }
            _ => None,
        }
    }

    fn named(&mut self, name: &str) -> Option<f64> {
        match name {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            _ => {}
        }
        self.eat(&Tok::Open)?;
        let value = self.sum()?;
        self.eat(&Tok::Close)?;
        match name {
            "sqrt" => (value >= 0.0).then(|| value.sqrt()),
            "sin" => Some(value.sin()),
            "cos" => Some(value.cos()),
            "tan" => Some(value.tan()),
            "ln" => (value > 0.0).then(|| value.ln()),
            "log" => (value > 0.0).then(|| value.log10()),
            "abs" => Some(value.abs()),
            _ => None,
        }
    }
}

pub fn eval(input: &str) -> Option<f64> {
    let toks = lex(&normalise(input))?;
    if toks.is_empty() {
        return None;
    }
    let mut p = Parser { toks, at: 0 };
    let value = p.sum()?;
    (p.at == p.toks.len() && value.is_finite()).then_some(value)
}

fn trim(text: &str) -> String {
    if !text.contains('.') {
        return text.to_string();
    }
    let kept = text.trim_end_matches('0').trim_end_matches('.');
    if kept.is_empty() || kept == "-" {
        "0".to_string()
    } else {
        kept.to_string()
    }
}

fn scientific(value: f64) -> String {
    let text = format!("{value:.*e}", SIG - 1);
    match text.split_once('e') {
        Some((mantissa, exponent)) => format!("{}e{exponent}", trim(mantissa)),
        None => text,
    }
}

pub fn format(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let size = value.abs();
    if size >= BIG || size < SMALL {
        return scientific(value);
    }
    let places = (SIG as i32 - 1 - size.log10().floor() as i32).clamp(0, 15) as usize;
    trim(&format!("{value:.places$}"))
}

fn worth_answering(input: &str) -> bool {
    let text = input.trim();
    text.contains('(') || text.char_indices().any(|(i, c)| matches!(c, '+' | '*' | '/' | '^' | '%') || (c == '-' && i > 0))
}

pub fn answer(query: &str) -> Option<String> {
    if !worth_answering(query) {
        return None;
    }
    eval(query).map(format)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_of_queries_becomes_an_answer_or_nothing() {
        let cases: [(&str, Option<&str>); 34] = [
            ("2+2", Some("4")),
            ("2 * (3 + 4) ^ 2", Some("98")),
            ("2*(3+4)^2", Some("98")),
            ("10-4-3", Some("3")),
            ("100/8", Some("12.5")),
            ("7%3", Some("1")),
            ("-2^2", Some("-4")),
            ("2^-1", Some("0.5")),
            ("2^3^2", Some("512")),
            ("-(3+4)", Some("-7")),
            ("--5+1", Some("6")),
            ("1/3", Some("0.3333333333")),
            ("0.1+0.2", Some("0.3")),
            ("1,5*2", Some("3")),
            ("1,000+1", Some("1001")),
            ("1,234,567+1", Some("1234568")),
            ("1,000.50*2", Some("2001")),
            ("sqrt(16)+1", Some("5")),
            ("abs(0-8)", Some("8")),
            ("ln(1)+1", Some("1")),
            ("log(1000)+0", Some("3")),
            ("2*pi", Some("6.283185307")),
            ("e^0", Some("1")),
            ("cos(0)*2", Some("2")),
            ("10^16", Some("1e16")),
            ("2^100", Some("1.2676506e30")),
            ("1/0", None),
            ("5%0", None),
            ("2^10000", None),
            ("sqrt(0-1)", None),
            ("ln(0)+1", None),
            ("2(3+4)", None),
            ("2 3", None),
            ("firefox", None),
        ];
        for (input, want) in cases {
            assert_eq!(answer(input).as_deref(), want, "{input}");
        }
    }

    #[test]
    fn a_bare_number_or_name_is_not_an_answer() {
        for input in ["42", "-5", "pi", "e", "", "   ", "rs", "2"] {
            assert_eq!(answer(input), None, "{input}");
        }
        assert_eq!(eval("42"), Some(42.0));
        assert_eq!(eval("pi"), Some(std::f64::consts::PI));
    }

    #[test]
    fn broken_expressions_answer_nothing() {
        for input in ["2+", "*2", "(2+3", "2+3)", "sqrt 16", "sqrt(", "nope(2)", "1..2+1", "2 + $", "()+1"] {
            assert_eq!(answer(input), None, "{input}");
        }
    }

    #[test]
    fn results_keep_ten_significant_digits_without_trailing_zeros() {
        assert_eq!(format(0.0), "0");
        assert_eq!(format(-0.0), "0");
        assert_eq!(format(98.0), "98");
        assert_eq!(format(1.0 / 3.0), "0.3333333333");
        assert_eq!(format(-1.0 / 3.0), "-0.3333333333");
        assert_eq!(format(1e15), "1e15");
        assert_eq!(format(1e21), "1e21");
        assert_eq!(format(1.5e-11), "1.5e-11");
        assert_eq!(format(123456789012.0), "123456789012");
    }
}
