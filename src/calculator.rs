//! Small, bounded arithmetic grammar. No variables, scripts or system calls.
pub fn evaluate(input: &str) -> Option<String> {
    let input = input.trim();
    if input.len() > 512 || input.is_empty() {
        return None;
    }
    let normalized = input
        .replace(',', ".")
        .replace('π', "pi")
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .to_ascii_lowercase();
    let mut parser = Parser {
        rest: &normalized,
        operation: false,
    };
    let value = parser.expr(0, 0)?;
    if !parser.rest.trim().is_empty() || !parser.operation || !value.is_finite() {
        return None;
    }
    // Preserve the significant digits of large integers. Rounding to 15
    // digits here can even turn the largest finite f64 into infinity.
    let rounded = if value.abs() >= 1e15 {
        value
    } else {
        format!("{value:.14e}").parse().ok()?
    };
    Some(if rounded == 0.0 {
        "0".into()
    } else if !(1e-9..1e15).contains(&rounded.abs()) {
        format!("{rounded:e}")
    } else {
        rounded.to_string()
    })
}

struct Parser<'a> {
    rest: &'a str,
    operation: bool,
}

impl Parser<'_> {
    fn take(&mut self, token: char) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(tail) = self.rest.strip_prefix(token) {
            self.rest = tail;
            true
        } else {
            false
        }
    }

    // Pratt parser. Powers associate right, with a tighter binding than negation.
    fn expr(&mut self, min: u8, depth: u8) -> Option<f64> {
        if depth > 48 {
            return None;
        }
        let mut left = if self.take('-') {
            -self.expr(5, depth + 1)?
        } else if self.take('+') {
            self.expr(5, depth + 1)?
        } else if self.take('(') {
            let n = self.expr(0, depth + 1)?;
            self.take(')').then_some(n)?
        } else if self.rest.as_bytes().first()?.is_ascii_alphabetic() {
            self.operation = true;
            let n = self
                .rest
                .bytes()
                .take_while(u8::is_ascii_alphanumeric)
                .count();
            let (name, tail) = self.rest.split_at(n);
            self.rest = tail;
            match name {
                "pi" => std::f64::consts::PI,
                "e" => std::f64::consts::E,
                _ => {
                    self.take('(').then_some(())?;
                    let x = self.expr(0, depth + 1)?;
                    self.take(')').then_some(())?;
                    match name {
                        "sqrt" => x.sqrt(),
                        "cbrt" => x.cbrt(),
                        "log" | "log10" => x.log10(),
                        "ln" => x.ln(),
                        "log2" => x.log2(),
                        "sin" => x.sin(),
                        "cos" => x.cos(),
                        "tan" => x.tan(),
                        "asin" => x.asin(),
                        "acos" => x.acos(),
                        "atan" => x.atan(),
                        "exp" => x.exp(),
                        "abs" => x.abs(),
                        "round" => x.round(),
                        _ => return None,
                    }
                }
            }
        } else {
            let mut n = self
                .rest
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            if self.rest[n..].starts_with('e') {
                self.operation = true;
                n += 1;
                if self.rest[n..].starts_with(['+', '-']) {
                    n += 1;
                }
                n += self.rest[n..]
                    .bytes()
                    .take_while(u8::is_ascii_digit)
                    .count();
            }
            let number = self.rest[..n].parse().ok()?;
            self.rest = &self.rest[n..];
            number
        };
        loop {
            if !left.is_finite() {
                return None;
            }
            self.rest = self.rest.trim_start();
            let Some(op) = self.rest.chars().next() else {
                break;
            };
            let (l, r) = match op {
                '+' | '-' => (1, 2),
                '*' | '/' => (3, 4),
                '^' => (6, 5),
                '%' => (7, 8),
                _ => break,
            };
            if l < min {
                break;
            }
            self.operation = true;
            self.rest = &self.rest[1..];
            if op == '%' {
                left /= 100.0;
                continue;
            }
            let rhs = self.expr(r, depth + 1)?;
            left = match op {
                '+' => left + rhs,
                '-' => left - rhs,
                '*' => left * rhs,
                '/' => left / rhs,
                '^' => left.powf(rhs),
                _ => unreachable!(),
            };
        }
        Some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_and_scientific() {
        for (s, out) in [
            ("12*3", "36"),
            ("sqrt(144)", "12"),
            ("sin(π/2)", "1"),
            ("-2^2", "-4"),
            ("2^3^2", "512"),
            ("2^-2", "0.25"),
            ("ln(e) + log(100)", "3"),
            ("200 × 15%", "30"),
            ("(0,1 + 0.2) ÷ 3", "0.1"),
            ("1e-10 * 3", "3e-10"),
        ] {
            assert_eq!(evaluate(s).as_deref(), Some(out), "{s}");
        }
    }

    #[test]
    fn large_finite_results_round_trip_without_losing_units() {
        for (input, expected) in [
            ("1000000000000000+1", 1_000_000_000_000_001.0),
            ("2^53-1", 9_007_199_254_740_991.0),
            ("1.7976931348623157e308", f64::MAX),
            ("-1.7976931348623157e308", f64::MIN),
        ] {
            assert_eq!(evaluate(input).unwrap().parse::<f64>().unwrap(), expected);
        }
        assert!(evaluate("1.7976931348623157e308*2").is_none());
    }

    #[test]
    fn reject_invalid_and_non_math_input() {
        for s in [
            "", " ", "2025", "ws", "2+2.exe", "sqrt(-1)", "1/0", "sin(", "2 2", "2+", "1..2",
            "x()", "1e999",
        ] {
            assert_eq!(evaluate(s), None, "{s}");
        }
        assert_eq!(evaluate(&"-".repeat(100)), None);
    }
}
