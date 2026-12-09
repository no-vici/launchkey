/// Active input mode determined by CLI flags or query prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefixMode<'a> {
    Apps(&'a str),
    Calc(&'a str),
    Shell(&'a str),
    Dmenu(&'a str),
}

pub fn parse_mode<'a>(query: &'a str, dmenu: bool) -> PrefixMode<'a> {
    if dmenu {
        return PrefixMode::Dmenu(query);
    }
    if let Some(expr) = query.strip_prefix('=') {
        return PrefixMode::Calc(expr.trim());
    }
    if let Some(cmd) = query.strip_prefix('!') {
        return PrefixMode::Shell(cmd.trim());
    }
    PrefixMode::Apps(query)
}

/// Evaluate a simple arithmetic expression (+, -, *, /, %, parentheses).
pub fn eval_calc(expr: &str) -> Option<String> {
    if expr.is_empty() {
        return None;
    }
    let tokens = tokenize(expr)?;
    let (val, rest) = parse_expr(&tokens)?;
    if !rest.is_empty() || !val.is_finite() {
        return None;
    }
    if (val - val.round()).abs() < 1e-9 {
        Some(format!("{}", val.round() as i64))
    } else {
        Some(format!("{:.6}", val).trim_end_matches('0').trim_end_matches('.').to_string())
    }
}

#[derive(Debug, Clone, Copy)]
enum Tok {
    Num(f64),
    Plus,
    Minus,
    Mul,
    Div,
    LParen,
    RParen,
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c.is_ascii_digit() || c == '.' {
            let mut num = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' {
                    num.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(num.parse().ok()?));
        } else {
            chars.next();
            out.push(match c {
                '+' => Tok::Plus,
                '-' => Tok::Minus,
                '*' => Tok::Mul,
                '/' => Tok::Div,
                '(' => Tok::LParen,
                ')' => Tok::RParen,
                _ => return None,
            });
        }
    }
    Some(out)
}

fn parse_expr(tokens: &[Tok]) -> Option<(f64, &[Tok])> {
    let (mut lhs, mut rest) = parse_term(tokens)?;
    while let Some(tok) = rest.first() {
        match tok {
            Tok::Plus => {
                let (rhs, r) = parse_term(&rest[1..])?;
                lhs += rhs;
                rest = r;
            }
            Tok::Minus => {
                let (rhs, r) = parse_term(&rest[1..])?;
                lhs -= rhs;
                rest = r;
            }
            _ => break,
        }
    }
    Some((lhs, rest))
}

fn parse_term(tokens: &[Tok]) -> Option<(f64, &[Tok])> {
    let (mut lhs, mut rest) = parse_factor(tokens)?;
    while let Some(tok) = rest.first() {
        match tok {
            Tok::Mul => {
                let (rhs, r) = parse_factor(&rest[1..])?;
                lhs *= rhs;
                rest = r;
            }
            Tok::Div => {
                let (rhs, r) = parse_factor(&rest[1..])?;
                if rhs == 0.0 {
                    return None;
                }
                lhs /= rhs;
                rest = r;
            }
            _ => break,
        }
    }
    Some((lhs, rest))
}

fn parse_factor(tokens: &[Tok]) -> Option<(f64, &[Tok])> {
    match tokens.first()? {
        Tok::Num(n) => Some((*n, &tokens[1..])),
        Tok::Minus => {
            let (v, r) = parse_factor(&tokens[1..])?;
            Some((-v, r))
        }
        Tok::LParen => {
            let (v, r) = parse_expr(&tokens[1..])?;
            match r.first()? {
                Tok::RParen => Some((v, &r[1..])),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::eval_calc;

    #[test]
    fn eval_calc_handles_basic_arithmetic() {
        assert_eq!(eval_calc("1250 * 1.08").as_deref(), Some("1350"));
        assert_eq!(eval_calc("(2 + 3) * 4 - 1").as_deref(), Some("19"));
        assert_eq!(eval_calc("10 / 4").as_deref(), Some("2.5"));
        assert_eq!(eval_calc("1 / 0"), None);
    }
}
