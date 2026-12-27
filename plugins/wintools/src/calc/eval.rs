use super::num::Num;

pub(super) const FUNCS: [&str; 10] = ["sqrt", "asin", "acos", "atan", "sin", "cos", "tan", "abs", "log", "ln"];
pub(super) const WORDS: [&str; 6] = ["exp", "pi", "xor", "and", "or", "e"];

/// Operators by rising precedence: or, xor, and, shifts, then + -, * /, ^, functions. Trigonometry is in degrees.
/// None = bad expression or no finite result.
#[cfg(test)]
pub fn eval(s: &str) -> Option<f64> { calc(s).map(|n| n.v) }

pub fn calc(s: &str) -> Option<Num> { calc_with(s, winrust_common::numbers::decimal_comma()) }

pub(super) fn calc_with(s: &str, decimal_comma: bool) -> Option<Num> {
    parse(&chars(s, decimal_comma)?, None, false)
}

/// The expression as the parser reads it.
pub(super) fn chars(s: &str, decimal_comma: bool) -> Option<Vec<char>> {
    let s = winrust_common::numbers::points(s, decimal_comma).replace('×', "*").replace('÷', "/").replace('−', "-");
    let s: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    (s.len() <= 1000).then_some(s) // also bounds the recursion below
}

/// `var`: the value of x, for a graph. There "2x" is a product, and trigonometry may be in radians.
pub(super) fn parse(s: &[char], var: Option<f64>, radians: bool) -> Option<Num> {
    let mut p = Parser { s, i: 0, depth: 0, var, radians };
    let v = p.or()?;
    (p.i == p.s.len() && v.v.is_finite()).then_some(v)
}

pub(super) fn int(v: f64) -> Option<i64> {
    (v.fract() == 0.0 && v.abs() < 9e15).then_some(v as i64)
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
    depth: u32,
    var: Option<f64>,
    radians: bool,
}

impl Parser<'_> {
    /// In a graph: does a factor follow with no sign between, as in "2x" or "3(x+1)"?
    fn implicit(&self) -> bool {
        let rest = &self.s[self.i..];
        let starts = |w: &str| w.chars().count() <= rest.len() && w.chars().zip(rest).all(|(a, &b)| a == b);
        self.var.is_some() && !starts("xor") && (FUNCS.iter().any(|f| starts(f)) || ["x", "(", "π", "√", "pi", "e"].iter().any(|w| starts(w)))
    }
    fn angle(&self, degrees: f64) -> f64 {
        if self.radians { degrees } else { degrees.to_radians() }
    }
    fn degrees(&self, radians: f64) -> f64 {
        if self.radians { radians } else { radians.to_degrees() }
    }
    fn eat(&mut self, word: &str) -> bool {
        let n = word.chars().count();
        let hit = self.s.len() >= self.i + n && self.s[self.i..self.i + n].iter().copied().eq(word.chars());
        if hit {
            self.i += n;
        }
        hit
    }
    fn or(&mut self) -> Option<Num> {
        let mut v = self.xor()?;
        while self.eat("or") || self.eat("|") {
            v = (v.bits()? | self.xor()?.bits()?).into();
        }
        Some(v)
    }
    fn xor(&mut self) -> Option<Num> {
        let mut v = self.and()?;
        while self.eat("xor") {
            v = (v.bits()? ^ self.and()?.bits()?).into();
        }
        Some(v)
    }
    fn and(&mut self) -> Option<Num> {
        let mut v = self.shift()?;
        while self.eat("and") || self.eat("&") {
            v = (v.bits()? & self.shift()?.bits()?).into();
        }
        Some(v)
    }
    fn shift(&mut self) -> Option<Num> {
        let mut v = self.sum()?;
        loop {
            let left = self.eat("<<");
            if !left && !self.eat(">>") {
                return Some(v);
            }
            let (a, n) = (v.bits()?, self.sum()?.bits().filter(|n| (0..64).contains(n))?);
            v = Num::from(if left { a << n } else { a >> n });
            v.bits()?; // more than 64 bits
        }
    }
    fn sum(&mut self) -> Option<Num> {
        let mut v = self.product()?;
        loop {
            let plus = self.eat("+");
            if !plus && !self.eat("-") {
                return Some(v);
            }
            let r = match winrust_common::numbers::percent_term(&self.s[self.i..]) {
                Some((p, n)) => {
                    self.i += n;
                    v.mul(p.into()).div(100.0.into())
                }
                None => self.product()?,
            };
            v = if plus { v.add(r) } else { v.sub(r) };
        }
    }
    fn product(&mut self) -> Option<Num> {
        let mut v = self.unary()?;
        loop {
            if self.eat("*") {
                v = v.mul(self.unary()?);
            } else if self.eat("/") {
                v = v.div(self.unary()?);
            } else if self.eat("mod") {
                v = v.rem(self.unary()?);
            } else if self.implicit() {
                v = v.mul(self.unary()?);
            } else {
                return Some(v);
            }
        }
    }
    fn unary(&mut self) -> Option<Num> {
        self.depth += 1;
        if self.depth > 100 {
            return None; // a pasted wall of brackets must not overflow the stack
        }
        let v = if self.eat("-") {
            let x = self.unary()?;
            Num::from(0).sub(x)
        } else if self.eat("+") {
            self.unary()?
        } else if self.eat("~") {
            (!self.unary()?.bits()?).into()
        } else {
            self.power()?
        };
        self.depth -= 1;
        Some(v)
    }
    fn power(&mut self) -> Option<Num> {
        let mut v = self.atom()?;
        loop {
            if self.eat("%") {
                v = v.div(100.0.into());
            } else if self.eat("!") {
                let n = v.bits().filter(|n| (0..=170).contains(n))?;
                v = (1..=n).fold(1.into(), |v, i| v.mul(i.into()));
            } else {
                break;
            }
        }
        if self.eat("^") {
            v = v.pow(self.unary()?);
        }
        Some(v)
    }
    /// Brackets end a function's argument: in "sin(30)^2" the power belongs to the sine, not to the angle.
    fn argument(&mut self) -> Option<Num> {
        if self.s.get(self.i) == Some(&'(') { self.atom() } else { self.unary() }
    }
    fn atom(&mut self) -> Option<Num> {
        for f in FUNCS {
            if self.eat(f) {
                let x = self.argument()?.v;
                return Some(match f {
                    "sqrt" => x.sqrt(),
                    // whole multiples of 180 come out as exactly zero
                    "sin" => round(self.angle(x).sin()),
                    "cos" => round(self.angle(x).cos()),
                    "tan" if round(self.angle(x).cos()) == 0.0 => return None,
                    "tan" => round(self.angle(x).tan()),
                    "asin" => self.degrees(x.asin()),
                    "acos" => self.degrees(x.acos()),
                    "atan" => self.degrees(x.atan()),
                    "abs" => x.abs(),
                    "log" => x.log10(),
                    _ => x.ln(),
                }.into());
            }
        }
        if self.eat("√") {
            return Some(self.argument()?.v.sqrt().into());
        }
        if self.eat("exp") {
            return Some(self.argument()?.v.exp().into());
        }
        if self.eat("pi") || self.eat("π") {
            return Some(std::f64::consts::PI.into());
        }
        if self.eat("e") {
            return Some(std::f64::consts::E.into());
        }
        if let Some(x) = self.var {
            if self.eat("x") {
                return Some(x.into());
            }
        }
        if self.eat("(") {
            let v = self.or()?;
            return self.eat(")").then_some(v);
        }
        // in a graph "0x" is nought times x
        let bases = if self.var.is_none() { 3 } else { 0 };
        for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)].into_iter().take(bases) {
            if self.eat(prefix) {
                let start = self.i;
                // "0xffand1": the a of "and" is not a hex digit
                while self.s.get(self.i).is_some_and(|c| c.is_digit(radix)) && !self.s[self.i..].starts_with(&['a', 'n', 'd']) {
                    self.i += 1;
                }
                return u64::from_str_radix(&self.s[start..self.i].iter().collect::<String>(), radix).ok().map(|v| i128::from(v).into());
            }
        }
        let start = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
            self.i += 1;
        }
        let s: String = self.s[start..self.i].iter().collect();
        s.parse::<i128>().map(Num::from).ok().or_else(|| s.parse::<f64>().map(Num::from).ok())
    }
}

pub(super) fn round(v: f64) -> f64 {
    (v * 1e14).round() / 1e14
}

/// What may stand in the field: digits, operators, the words the buttons write and, for programmers, hex literals.
pub fn clean(s: &str, programmer: bool) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let mut rest = run.as_str();
        while !rest.is_empty() {
            let word = FUNCS.iter().chain(&WORDS).chain(&["mod"]).find(|w| rest.starts_with(**w));
            let first = rest.chars().next().unwrap();
            if let Some(w) = word {
                out.push_str(w);
                rest = &rest[w.len()..];
                continue;
            }
            if programmer && "abcdefxoABCDEF".contains(first) {
                out.push(first.to_ascii_lowercase());
            }
            rest = &rest[first.len_utf8()..];
        }
        run.clear();
    };
    for c in s.chars() {
        if c.is_ascii_alphabetic() {
            run.push(c);
            continue;
        }
        flush(&mut run, &mut out);
        if c.is_ascii_digit() || " .,+-*/^%()!&|~<>√×÷−π".contains(c) {
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Whole numbers that `int` counts as exact keep every digit. Anything else gets 15 significant digits, so 0.1+0.2 reads as 0.3.
/// The output parses back with `eval`.
pub fn show(v: f64) -> String {
    if let Some(n) = int(v) {
        return n.to_string();
    }
    let r: f64 = format!("{v:.14e}").parse().unwrap_or(v);
    if r != 0.0 && !(1e-9..1e15).contains(&r.abs()) {
        let s = format!("{r:e}");
        let (m, e) = s.split_once('e').unwrap();
        format!("({m}*10^{e})")
    } else {
        format!("{}", r + 0.0)
    }
}
