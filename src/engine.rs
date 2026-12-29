//! Calculator logic, independent of the UI. What the user types is kept as a list of tokens.

use std::hash::{BuildHasher, Hasher, RandomState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    /// `3 √ 8` is the cube root of 8.
    Root,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Sinh,
    Cosh,
    Tanh,
    Asin,
    Acos,
    Atan,
    Asinh,
    Acosh,
    Atanh,
    Ln,
    Log10,
    Log2,
    Sqrt,
    Cbrt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Postfix {
    Percent,
    Factorial,
    Square,
    Cube,
    Inverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Const {
    Pi,
    E,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    Clear,
    Add,
    Subtract,
    Recall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Dot,
    Op(Op),
    Equals,
    Clear,
    Backspace,
    Negate,
    Open,
    Close,
    Func(Func),
    Postfix(Postfix),
    Const(Const),
    ExpE,
    Exp10,
    Exp2,
    Exponent,
    Random,
    Memory(Memory),
    Angle,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    /// A number being typed, such as "-12.5" or "3E-8".
    Num(String),
    /// A computed number, kept at full precision.
    Value(f64),
    Const(Const),
    Op(Op),
    Neg,
    Open,
    Close,
    /// A function together with its opening bracket.
    Func(Func),
    Postfix(Postfix),
}

impl Token {
    fn ends_operand(&self) -> bool {
        matches!(
            self,
            Token::Num(_) | Token::Value(_) | Token::Const(_) | Token::Close | Token::Postfix(_)
        )
    }

    fn opens(&self) -> bool {
        matches!(self, Token::Open | Token::Func(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Normal,
    Italic,
    Super,
    Sub,
    /// A placeholder, such as a bracket that will be closed automatically.
    Ghost,
}

/// A piece of text in one style.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: Style,
}

pub fn span(text: impl Into<String>, style: Style) -> Span {
    Span {
        text: text.into(),
        style,
    }
}

pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub expression: Vec<Span>,
    pub value: f64,
}

type Outcome = Result<f64, &'static str>;

const MAX_DIGITS: usize = 15;
const MAX_HISTORY: usize = 100;
const UNDEFINED: &str = "Undefined";
const OVERFLOW: &str = "Overflow";

#[derive(Default)]
pub struct Calculator {
    tokens: Vec<Token>,
    /// Set after "=", while `tokens` still holds the calculation.
    outcome: Option<Outcome>,
    memory: f64,
    pub radians: bool,
    /// Oldest first.
    pub history: Vec<Entry>,
}

impl Calculator {
    pub fn press(&mut self, key: Key) {
        match key {
            Key::Equals => return self.equals(),
            Key::Clear => return self.clear(),
            Key::Angle => {
                self.radians = !self.radians;
                return;
            }
            Key::Memory(m) if m != Memory::Recall => return self.store(m),
            // Go back to editing the calculation.
            Key::Backspace if self.outcome.is_some() => {
                self.outcome = None;
                return;
            }
            _ => {}
        }
        if let Some(outcome) = self.outcome.take() {
            self.tokens.clear();
            // These carry on from the answer; everything else starts afresh.
            if let (Ok(v), Key::Op(_) | Key::Postfix(_) | Key::Negate) = (outcome, key) {
                self.tokens.push(Token::Value(v));
            }
        }
        match key {
            Key::Digit(d) => self.digit(d),
            Key::Dot => {
                let s = self.number();
                if !s.contains(['.', 'E']) {
                    s.push('.');
                }
            }
            Key::Op(op) => self.operator(op),
            Key::Backspace => self.backspace(),
            Key::Negate => self.negate(),
            Key::Open => self.operand(Token::Open),
            Key::Close => {
                if self.depth() > 0 && self.ends_operand() {
                    self.tokens.push(Token::Close);
                }
            }
            Key::Func(f) => self.operand(Token::Func(f)),
            Key::Postfix(p) => {
                if self.ends_operand() {
                    self.tokens.push(Token::Postfix(p));
                } else if p == Postfix::Inverse {
                    self.operand(Token::Num("1".into()));
                    self.operator(Op::Div);
                }
            }
            Key::Const(c) => self.operand(Token::Const(c)),
            Key::ExpE => self.power_of(Token::Const(Const::E)),
            Key::Exp10 => self.power_of(Token::Num("10".into())),
            Key::Exp2 => self.power_of(Token::Num("2".into())),
            Key::Exponent => {
                if let Some(Token::Num(s)) = self.tokens.last_mut()
                    && !s.contains('E')
                {
                    s.push('E');
                }
            }
            Key::Random => self.operand(Token::Value(random())),
            Key::Memory(_) => self.operand(Token::Value(self.memory)),
            Key::Equals | Key::Clear | Key::Angle => unreachable!("handled above"),
        }
    }

    /// The large line: what is being typed, or the answer.
    pub fn display(&self) -> Vec<Span> {
        match &self.outcome {
            Some(Ok(v)) => vec![span(format_number(*v), Style::Normal)],
            Some(Err(e)) => vec![span(*e, Style::Normal)],
            None if self.tokens.is_empty() => vec![span("0", Style::Normal)],
            None => self.spans(true),
        }
    }

    /// The small line: the calculation that led to the answer.
    pub fn expression(&self) -> Vec<Span> {
        if self.outcome.is_some() {
            self.spans(false)
        } else {
            Vec::new()
        }
    }

    /// Whether the clear key reads "C" rather than "AC".
    pub fn is_typing(&self) -> bool {
        self.outcome.is_none() && !self.tokens.is_empty()
    }

    pub fn has_memory(&self) -> bool {
        self.memory != 0.0
    }

    /// Continues from an answer in the history.
    pub fn recall(&mut self, value: f64) {
        self.tokens = vec![Token::Value(value)];
        self.outcome = None;
    }

    fn clear(&mut self) {
        self.tokens.clear();
        self.outcome = None;
    }

    fn ends_operand(&self) -> bool {
        self.tokens.last().is_some_and(Token::ends_operand)
    }

    fn depth(&self) -> usize {
        let opened = self.tokens.iter().filter(|t| t.opens()).count();
        opened - self.tokens.iter().filter(|t| **t == Token::Close).count()
    }

    /// Adds a token that starts a new operand, multiplying if one just ended.
    fn operand(&mut self, token: Token) {
        if self.ends_operand() {
            self.tokens.push(Token::Op(Op::Mul));
        }
        self.tokens.push(token);
    }

    fn power_of(&mut self, base: Token) {
        self.operand(base);
        self.tokens.push(Token::Op(Op::Pow));
    }

    /// The number being typed, starting one if needed.
    fn number(&mut self) -> &mut String {
        if !matches!(self.tokens.last(), Some(Token::Num(_))) {
            self.operand(Token::Num("0".into()));
        }
        match self.tokens.last_mut() {
            Some(Token::Num(s)) => s,
            _ => unreachable!("a number was just added"),
        }
    }

    fn digit(&mut self, d: u8) {
        let s = self.number();
        let (part, max) = match s.find('E') {
            Some(i) => (&s[i..], 3),
            None => (&s[..], MAX_DIGITS),
        };
        if part.bytes().filter(u8::is_ascii_digit).count() >= max {
            return;
        }
        if s == "0" || s == "-0" {
            s.pop();
        }
        s.push(char::from(b'0' + d));
    }

    fn operator(&mut self, op: Op) {
        match self.tokens.last_mut() {
            None => self.tokens.extend([Token::Num("0".into()), Token::Op(op)]),
            Some(Token::Op(last)) => *last = op,
            Some(t) if t.ends_operand() => self.tokens.push(Token::Op(op)),
            Some(_) if op == Op::Sub => self.negate(),
            Some(_) => {}
        }
    }

    fn backspace(&mut self) {
        if let Some(Token::Num(s)) = self.tokens.last_mut() {
            s.pop();
            if s.ends_with("E-") {
                s.pop();
            }
            if !s.is_empty() && s != "-" {
                return;
            }
        }
        self.tokens.pop();
    }

    fn negate(&mut self) {
        if !self.ends_operand() {
            if self.tokens.last() == Some(&Token::Neg) {
                self.tokens.pop();
            } else {
                self.tokens.push(Token::Num("-0".into()));
            }
            return;
        }
        match self.tokens.last_mut() {
            Some(Token::Num(s)) => {
                let at = s.find('E').map_or(0, |i| i + 1);
                if s[at..].starts_with('-') {
                    s.remove(at);
                } else {
                    s.insert(at, '-');
                }
            }
            Some(Token::Value(v)) => *v = -*v,
            _ => {
                let start = self.operand_start();
                if start > 0 && self.tokens[start - 1] == Token::Neg {
                    self.tokens.remove(start - 1);
                } else {
                    self.tokens.insert(start, Token::Neg);
                }
            }
        }
    }

    /// Where the last operand begins, including any function and brackets.
    fn operand_start(&self) -> usize {
        let mut i = self.tokens.len();
        let mut depth = 0;
        while i > 0 {
            i -= 1;
            match &self.tokens[i] {
                Token::Close => depth += 1,
                t if t.opens() => depth -= 1,
                Token::Postfix(_) if depth == 0 => continue,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        i
    }

    fn equals(&mut self) {
        if let Some(outcome) = self.outcome {
            // "=" again repeats the last step: 2 + 3 = = gives 8.
            let [.., op @ Token::Op(_), last @ (Token::Num(_) | Token::Value(_))] = &self.tokens[..] else {
                return;
            };
            let Ok(v) = outcome else { return };
            self.tokens = vec![Token::Value(v), op.clone(), last.clone()];
        }
        let end = self.complete_len();
        self.tokens.truncate(end);
        if end == 0 {
            return;
        }
        for _ in 0..self.depth() {
            self.tokens.push(Token::Close);
        }
        let outcome = evaluate(&self.tokens, self.radians);
        self.outcome = Some(outcome);
        if let (Ok(value), true) = (outcome, self.tokens.len() > 1) {
            self.history.push(Entry {
                expression: self.spans(false),
                value,
            });
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
        }
    }

    /// The length without unfinished tokens at the end, such as "5 +" or "sin(".
    fn complete_len(&self) -> usize {
        self.tokens.iter().rposition(Token::ends_operand).map_or(0, |i| i + 1)
    }

    fn store(&mut self, m: Memory) {
        let current = match self.outcome {
            Some(outcome) => outcome,
            None => evaluate(&self.tokens[..self.complete_len()], self.radians),
        };
        match (m, current) {
            (Memory::Clear, _) => self.memory = 0.0,
            (Memory::Add, Ok(v)) => self.memory += v,
            (Memory::Subtract, Ok(v)) => self.memory -= v,
            _ => {}
        }
    }

    fn spans(&self, ghosts: bool) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        let mut depth = 0;
        // The bracket depth at which a raised exponent started.
        let mut raised: Option<usize> = None;
        for (i, t) in self.tokens.iter().enumerate() {
            let next = self.tokens.get(i + 1);
            let is_index = next == Some(&Token::Op(Op::Root)) && *t != Token::Close;
            let base = if raised.is_some() || is_index {
                Style::Super
            } else {
                Style::Normal
            };
            // "5 × −3" and "−3 squared" need brackets to read correctly.
            let bracket =
                i > 0 && !self.tokens[i - 1].opens() || matches!(next, Some(Token::Postfix(_) | Token::Op(Op::Pow)));
            let number = |s: String| {
                if s.starts_with('−') && bracket {
                    format!("({s})")
                } else {
                    s
                }
            };
            let (text, style) = match t {
                Token::Num(s) => (number(pretty(s)), base),
                Token::Value(v) => (number(format_number(*v)), base),
                Token::Const(Const::Pi) => ("π".into(), base),
                Token::Const(Const::E) if base == Style::Normal => ("e".into(), Style::Italic),
                Token::Const(Const::E) => ("e".into(), base),
                Token::Op(Op::Pow) => (String::new(), base),
                Token::Op(op) => (op_symbol(*op).into(), base),
                Token::Neg => ("−".into(), base),
                Token::Open => ("(".into(), base),
                Token::Close => (")".into(), base),
                Token::Func(f) => {
                    let (name, sup, sub) = func_name(*f);
                    if !sup.is_empty() && matches!(f, Func::Cbrt) {
                        out.push(span(sup, Style::Super));
                    }
                    out.push(span(name, base));
                    if !sup.is_empty() && !matches!(f, Func::Cbrt) {
                        out.push(span(sup, Style::Super));
                    }
                    if !sub.is_empty() {
                        out.push(span(sub, Style::Sub));
                    }
                    ("(".into(), base)
                }
                Token::Postfix(Postfix::Percent) => ("%".into(), base),
                Token::Postfix(Postfix::Factorial) => ("!".into(), base),
                Token::Postfix(Postfix::Square) => ("2".into(), Style::Super),
                Token::Postfix(Postfix::Cube) => ("3".into(), Style::Super),
                Token::Postfix(Postfix::Inverse) => ("−1".into(), Style::Super),
            };
            if !text.is_empty() {
                out.push(span(text, style));
            }
            if t.opens() {
                depth += 1;
            } else if *t == Token::Close {
                depth -= 1;
            }
            if *t == Token::Op(Op::Pow) {
                raised = raised.or(Some(depth));
                if next.is_none() && ghosts {
                    out.push(span("y", Style::Ghost));
                }
            } else if raised == Some(depth)
                && t.ends_operand()
                && !matches!(next, Some(Token::Postfix(_) | Token::Op(Op::Pow)))
            {
                raised = None;
            }
        }
        if ghosts && depth > 0 {
            out.push(span(")".repeat(depth), Style::Ghost));
        }
        out
    }
}

fn op_symbol(op: Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Sub => "−",
        Op::Mul => "×",
        Op::Div => "÷",
        Op::Pow => "^",
        Op::Root => "√",
    }
}

/// A function's name, and what is written raised and lowered beside it.
fn func_name(f: Func) -> (&'static str, &'static str, &'static str) {
    match f {
        Func::Sin => ("sin", "", ""),
        Func::Cos => ("cos", "", ""),
        Func::Tan => ("tan", "", ""),
        Func::Sinh => ("sinh", "", ""),
        Func::Cosh => ("cosh", "", ""),
        Func::Tanh => ("tanh", "", ""),
        Func::Asin => ("sin", "−1", ""),
        Func::Acos => ("cos", "−1", ""),
        Func::Atan => ("tan", "−1", ""),
        Func::Asinh => ("sinh", "−1", ""),
        Func::Acosh => ("cosh", "−1", ""),
        Func::Atanh => ("tanh", "−1", ""),
        Func::Ln => ("ln", "", ""),
        Func::Log10 => ("log", "", "10"),
        Func::Log2 => ("log", "", "2"),
        Func::Sqrt => ("√", "", ""),
        Func::Cbrt => ("√", "3", ""),
    }
}

fn evaluate(tokens: &[Token], radians: bool) -> Outcome {
    let v = Parser { tokens, at: 0, radians }.sum()?;
    if v.is_nan() {
        Err(UNDEFINED)
    } else if v.is_infinite() {
        Err(OVERFLOW)
    } else {
        Ok(v)
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    radians: bool,
}

impl<'a> Parser<'a> {
    fn next_op(&mut self, wanted: &[Op]) -> Option<Op> {
        match self.tokens.get(self.at) {
            Some(Token::Op(op)) if wanted.contains(op) => {
                self.at += 1;
                Some(*op)
            }
            _ => None,
        }
    }

    fn sum(&mut self) -> Outcome {
        let mut v = self.product()?.0;
        while let Some(op) = self.next_op(&[Op::Add, Op::Sub]) {
            let (mut r, percent) = self.product()?;
            if percent {
                r *= v; // 200 + 10% adds 10% of 200
            }
            v = if op == Op::Add { v + r } else { v - r };
        }
        Ok(v)
    }

    /// Also says whether the value is a lone percentage. So do `power` and `postfix`.
    fn product(&mut self) -> Result<(f64, bool), &'static str> {
        let (mut v, mut percent) = self.power()?;
        while let Some(op) = self.next_op(&[Op::Mul, Op::Div]) {
            percent = false;
            let r = self.power()?.0;
            if op == Op::Mul {
                v *= r;
            } else if r == 0.0 {
                return Err(UNDEFINED);
            } else {
                v /= r;
            }
        }
        Ok((v, percent))
    }

    fn power(&mut self) -> Result<(f64, bool), &'static str> {
        if self.tokens.get(self.at) == Some(&Token::Neg) {
            self.at += 1;
            let (v, percent) = self.power()?;
            return Ok((-v, percent));
        }
        let (base, percent) = self.postfix()?;
        match self.next_op(&[Op::Pow, Op::Root]) {
            Some(Op::Pow) => {
                let exponent = self.power()?.0;
                if base == 0.0 && exponent < 0.0 {
                    return Err(UNDEFINED);
                }
                Ok((base.powf(exponent), false))
            }
            Some(_) => Ok((root(self.power()?.0, base)?, false)),
            None => Ok((base, percent)),
        }
    }

    fn postfix(&mut self) -> Result<(f64, bool), &'static str> {
        let mut v = self.atom()?;
        let mut percent = false;
        while let Some(Token::Postfix(p)) = self.tokens.get(self.at) {
            self.at += 1;
            percent = *p == Postfix::Percent;
            v = match p {
                Postfix::Percent => v / 100.0,
                Postfix::Factorial => factorial(v)?,
                Postfix::Square => v * v,
                Postfix::Cube => v * v * v,
                Postfix::Inverse if v == 0.0 => return Err(UNDEFINED),
                Postfix::Inverse => 1.0 / v,
            };
        }
        Ok((v, percent))
    }

    fn atom(&mut self) -> Outcome {
        let tokens = self.tokens;
        let token = tokens.get(self.at).ok_or(UNDEFINED)?;
        self.at += 1;
        match token {
            // "5E" and "5E-" are still being typed.
            Token::Num(s) => s
                .trim_end_matches('-')
                .trim_end_matches('E')
                .parse()
                .map_err(|_| UNDEFINED),
            Token::Value(v) => Ok(*v),
            Token::Const(Const::Pi) => Ok(std::f64::consts::PI),
            Token::Const(Const::E) => Ok(std::f64::consts::E),
            Token::Open | Token::Func(_) => {
                let v = self.sum()?;
                if tokens.get(self.at) == Some(&Token::Close) {
                    self.at += 1;
                }
                if let Token::Func(f) = token {
                    self.apply(*f, v)
                } else {
                    Ok(v)
                }
            }
            _ => Err(UNDEFINED),
        }
    }

    fn apply(&self, f: Func, v: f64) -> Outcome {
        let to_angle = |v: f64| if self.radians { v } else { v.to_degrees() };
        let r = match f {
            Func::Sin => self.sin_cos(v).0,
            Func::Cos => self.sin_cos(v).1,
            Func::Tan => match self.sin_cos(v) {
                (_, 0.0) => return Err(UNDEFINED),
                (s, c) => s / c,
            },
            Func::Sinh => v.sinh(),
            Func::Cosh => v.cosh(),
            Func::Tanh => v.tanh(),
            Func::Asin => to_angle(v.asin()),
            Func::Acos => to_angle(v.acos()),
            Func::Atan => to_angle(v.atan()),
            Func::Asinh => v.asinh(),
            Func::Acosh => v.acosh(),
            Func::Atanh if v.abs() == 1.0 => return Err(UNDEFINED),
            Func::Atanh => v.atanh(),
            Func::Ln | Func::Log10 | Func::Log2 if v <= 0.0 => return Err(UNDEFINED),
            Func::Ln => v.ln(),
            Func::Log10 => v.log10(),
            Func::Log2 => v.log2(),
            Func::Sqrt => v.sqrt(),
            Func::Cbrt => v.cbrt(),
        };
        if r.is_nan() { Err(UNDEFINED) } else { Ok(r) }
    }

    /// Sine and cosine, exactly 0 where they should be: sin 180° and cos(π ÷ 2).
    fn sin_cos(&self, v: f64) -> (f64, f64) {
        let (s, c) = if self.radians {
            v.sin_cos()
        } else {
            (v % 360.0).to_radians().sin_cos()
        };
        let snap = |x: f64| if v.abs() > 1.0 && x.abs() < 1e-15 { 0.0 } else { x };
        (snap(s), snap(c))
    }
}

fn root(v: f64, index: f64) -> Outcome {
    if index == 0.0 || (v == 0.0 && index < 0.0) {
        return Err(UNDEFINED);
    }
    let r = if v < 0.0 && index % 2.0 != 0.0 && index.fract() == 0.0 {
        -(-v).powf(1.0 / index)
    } else {
        v.powf(1.0 / index)
    };
    // 1 ÷ 3 is inexact, so prefer a whole root when it fits: 3 √ 1000 is 10.
    Ok(if r.round().powf(index) == v { r.round() } else { r })
}

fn factorial(v: f64) -> Outcome {
    if v > 170.7 {
        Err(OVERFLOW)
    } else if v.fract() == 0.0 {
        if v < 0.0 {
            Err(UNDEFINED)
        } else {
            Ok((1..=v as u32).map(f64::from).product())
        }
    } else {
        Ok(gamma(v + 1.0))
    }
}

/// The gamma function, which extends factorials to fractions (Lanczos approximation).
fn gamma(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let pi = std::f64::consts::PI;
    if x < 0.5 {
        return pi / ((pi * x).sin() * gamma(1.0 - x));
    }
    let x = x - 1.0;
    let t = x + G + 0.5;
    let sum: f64 = C[0]
        + C.iter()
            .enumerate()
            .skip(1)
            .map(|(i, c)| c / (x + i as f64))
            .sum::<f64>();
    // Split the power so that it doesn't overflow before e^-t shrinks it.
    let half = t.powf((x + 0.5) / 2.0);
    (2.0 * pi).sqrt() * half * (-t).exp() * half * sum
}

/// From 0 up to 1. The standard library seeds each `RandomState` randomly.
fn random() -> f64 {
    (RandomState::new().build_hasher().finish() >> 11) as f64 / (1u64 << 53) as f64
}

/// Rounds to 12 significant digits, which hides binary noise (0.1 + 0.2).
pub fn format_number(v: f64) -> String {
    let rounded: f64 = format!("{v:.11e}").parse().unwrap_or(v);
    let s = if v == 0.0 {
        "0".into()
    } else if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v}") // whole numbers this small are exact
    } else if !(1e-9..1e15).contains(&rounded.abs()) {
        format!("{rounded:e}")
    } else {
        format!("{rounded}")
    };
    pretty(&s)
}

/// Adds thousands separators and proper minus signs.
fn pretty(s: &str) -> String {
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |rest| ("−", rest));
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let mut out = String::from(sign);
    for (i, c) in s[..end].chars().enumerate() {
        if i > 0 && (end - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out + &s[end..].replace('-', "−").replace('E', "e")
}

/// One line per calculation, for saving. `parse_history` reads it back.
pub fn write_history(history: &[Entry]) -> String {
    let line = |e: &Entry| {
        let spans: String = e
            .expression
            .iter()
            .map(|s| format!("\t{}{}", style_code(s.style), s.text))
            .collect();
        format!("{:e}{spans}\n", e.value)
    };
    history.iter().map(line).collect()
}

pub fn parse_history(text: &str) -> Vec<Entry> {
    let entry = |line: &str| {
        let mut parts = line.split('\t');
        let value = parts.next()?.parse().ok()?;
        let expression = parts
            .map(|p| {
                let code = p.chars().next()?;
                let style = [Style::Normal, Style::Italic, Style::Super, Style::Sub]
                    .into_iter()
                    .find(|s| style_code(*s) == code)?;
                Some(span(&p[code.len_utf8()..], style))
            })
            .collect::<Option<_>>()?;
        Some(Entry { expression, value })
    };
    text.lines().filter_map(entry).collect()
}

fn style_code(style: Style) -> char {
    match style {
        Style::Normal => 'n',
        Style::Italic => 'i',
        Style::Super => '^',
        Style::Sub => '_',
        Style::Ghost => '?',
    }
}
