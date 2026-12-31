#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Percent,
    Power,
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Option<Vec<Token>> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            b'-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            b'*' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    tokens.push(Token::Power);
                    i += 2;
                } else {
                    tokens.push(Token::Star);
                    i += 1;
                }
            }
            b'^' => {
                tokens.push(Token::Power);
                i += 1;
            }
            b'/' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    tokens.push(Token::FloorDiv);
                    i += 2;
                } else {
                    tokens.push(Token::Slash);
                    i += 1;
                }
            }
            b'%' => {
                tokens.push(Token::Percent);
                i += 1;
            }
            b'(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            b')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let start = i;
                let mut seen_dot = false;
                while i < bytes.len() {
                    let ch = bytes[i];
                    if ch.is_ascii_digit() {
                        i += 1;
                    } else if ch == b'.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                let slice = std::str::from_utf8(&bytes[start..i]).ok()?;
                let num = slice.parse::<f64>().ok()?;
                if !num.is_finite() {
                    return None;
                }
                tokens.push(Token::Number(num));
            }
            _ => return None,
        }
    }
    Some(tokens)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&'a Token> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.next();
                    left += self.parse_term()?;
                }
                Token::Minus => {
                    self.next();
                    left -= self.parse_term()?;
                }
                _ => break,
            }
            if !left.is_finite() {
                return None;
            }
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Star => {
                    self.next();
                    left *= self.parse_unary()?;
                }
                Token::Slash => {
                    self.next();
                    let right = self.parse_unary()?;
                    if right == 0.0 {
                        return None;
                    }
                    left /= right;
                }
                Token::FloorDiv => {
                    self.next();
                    let right = self.parse_unary()?;
                    if right == 0.0 {
                        return None;
                    }
                    left = (left / right).floor();
                }
                Token::Percent => {
                    self.next();
                    let right = self.parse_unary()?;
                    if right == 0.0 {
                        return None;
                    }
                    left %= right;
                }
                _ => break,
            }
            if !left.is_finite() {
                return None;
            }
        }
        Some(left)
    }

    fn parse_unary(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let res = match self.peek() {
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.next();
                Some(-self.parse_unary()?)
            }
            _ => self.parse_power(),
        };
        self.depth -= 1;
        res
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Power)) {
            self.next();
            let exp = self.parse_unary()?;
            if exp.abs() > 100.0 {
                return None;
            }
            let val = base.powf(exp);
            if !val.is_finite() {
                return None;
            }
            return Some(val);
        }
        Some(base)
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Number(n) => Some(*n),
            Token::LParen => {
                let inner = self.parse_expr()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return None;
                }
                Some(inner)
            }
            _ => None,
        }
    }
}

/// Safely evaluates basic arithmetic expressions without executing code.
pub fn safe_eval_math(expr: &str) -> Option<String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return None;
    }
    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return None;
    }
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        depth: 0,
    };
    let result = parser.parse_expr()?;
    if parser.pos != tokens.len() || !result.is_finite() {
        return None;
    }
    if result.abs() < 1e15 && (result - result.round()).abs() < 1e-12 {
        let int_val = result.round() as i64;
        Some(int_val.to_string())
    } else {
        let raw_rounded = (result * 1_000_000.0).round() / 1_000_000.0;
        let rounded = if raw_rounded == 0.0 { 0.0 } else { raw_rounded };
        let s = format!("{rounded:.6}");
        Some(s.trim_end_matches('0').trim_end_matches('.').to_string())
    }
}
