//! The conditions a scenario expects: comparisons of measured quantities, joined by `and`
//! and `or`. `z.upright > 0.8`, `wall.travelled < 0.05 and z.speed < 2`,
//! `dist(z, crate) < 1.5`, `time > 2`. A body's quantities: x, y, z (its pelvis), height (the
//! pelvis over the floor as a share of standing), upright (the chest's up, 1 upright, 0 on its
//! side, -1 upside down), head (the head's height, metres), speed (m/s), travelled
//! (metres along the floor from the start), standing (1 when upright and the head is at four
//! fifths of standing, else 0). A prop's: x, y, z, speed, travelled, up (its up's Y), turned
//! (degrees from how it started). A vehicle's: x, y, z (its chassis), speed, kmh, forward
//! (m/s along its nose, negative reversing), travelled, up, roll (degrees its up is off the
//! world's), turned (degrees its heading is off the start's), panels (still welded), lost
//! (torn off), rpm, gear, wheels_down (wheels touching something). A rope's: length (as
//! the winch has it), tension (N), span (metres between its ends), broken (1 once snapped).

use crate::scenario::{Scenario, Thing};

pub const BODY_QUANTITIES: &[&str] = &[
    "x",
    "y",
    "z",
    "height",
    "upright",
    "head",
    "speed",
    "travelled",
    "standing",
    "belly",
    "side",
    "mode",
    "falls",
    "ups",
    "lay",
];
pub const PROP_QUANTITIES: &[&str] = &["x", "y", "z", "speed", "travelled", "up", "turned"];

#[derive(Debug, Clone)]
pub enum Num {
    Lit(f32),
    Time,
    Get(String, String),
    Dist(String, String),
    Neg(Box<Num>),
    Bin(Box<Num>, char, Box<Num>),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Cmp(Num, &'static str, Num),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
}

/// When a condition must hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    End,
    Always,
    Ever,
    At(f32),
    By(f32),
    From(f32),
}

impl When {
    pub fn parse(s: &str) -> Result<When, String> {
        let words: Vec<&str> = s.split_whitespace().collect();
        let time = |w: Option<&&str>| -> Result<f32, String> {
            w.and_then(|w| w.trim_end_matches('s').parse().ok())
                .ok_or_else(|| format!("when {s:?}: wants a time in seconds after the word"))
        };
        match words.as_slice() {
            ["end"] => Ok(When::End),
            ["always"] => Ok(When::Always),
            ["ever"] => Ok(When::Ever),
            ["at", ..] if words.len() == 2 => Ok(When::At(time(words.get(1))?)),
            ["by", ..] if words.len() == 2 => Ok(When::By(time(words.get(1))?)),
            ["from", ..] if words.len() == 2 => Ok(When::From(time(words.get(1))?)),
            _ => Err(format!(
                "when {s:?}: one of end, always, ever, at T, by T, from T"
            )),
        }
    }

    pub fn time(self) -> Option<f32> {
        match self {
            When::At(t) | When::By(t) | When::From(t) => Some(t),
            _ => None,
        }
    }

    pub fn describe(self) -> String {
        match self {
            When::End => "at the end".into(),
            When::Always => "throughout".into(),
            When::Ever => "at some point".into(),
            When::At(t) => format!("at {t} s"),
            When::By(t) => format!("by {t} s"),
            When::From(t) => format!("from {t} s on"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f32),
    Word(String),
    Sym(&'static str),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let start = i;
            while i < b.len() && ((b[i] as char).is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            let n = s[start..i]
                .parse()
                .map_err(|_| format!("bad number {:?}", &s[start..i]))?;
            out.push(Tok::Num(n));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Word(s[start..i].to_string()));
        } else {
            let two = s.get(i..i + 2).unwrap_or("");
            let sym = match two {
                "<=" | ">=" | "==" | "!=" => {
                    i += 2;
                    match two {
                        "<=" => "<=",
                        ">=" => ">=",
                        "==" => "==",
                        _ => "!=",
                    }
                }
                _ => {
                    i += 1;
                    match c {
                        '<' => "<",
                        '>' => ">",
                        '+' => "+",
                        '-' => "-",
                        '*' => "*",
                        '/' => "/",
                        '(' => "(",
                        ')' => ")",
                        ',' => ",",
                        '.' => ".",
                        _ => return Err(format!("unexpected {c:?}")),
                    }
                }
            };
            out.push(Tok::Sym(sym));
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at).cloned();
        self.at += 1;
        t
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.peek() == Some(&Tok::Sym(leak(s))) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Word(x)) if x == w) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn word(&mut self, what: &str) -> Result<String, String> {
        match self.next() {
            Some(Tok::Word(w)) => Ok(w),
            other => Err(format!("wanted {what}, found {}", show(other.as_ref()))),
        }
    }

    fn or(&mut self) -> Result<Expr, String> {
        let mut left = self.and()?;
        while self.eat_word("or") {
            left = Expr::Or(Box::new(left), Box::new(self.and()?));
        }
        Ok(left)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut left = self.cmp()?;
        while self.eat_word("and") {
            left = Expr::And(Box::new(left), Box::new(self.cmp()?));
        }
        Ok(left)
    }
    fn cmp(&mut self) -> Result<Expr, String> {
        // A parenthesised condition, or a comparison of two sums.
        if self.peek() == Some(&Tok::Sym("(")) {
            let save = self.at;
            self.at += 1;
            if let Ok(e) = self.or() {
                if self.eat_sym(")") {
                    return Ok(e);
                }
            }
            self.at = save;
        }
        let left = self.sum()?;
        let op = match self.next() {
            Some(Tok::Sym(s)) if ["<", "<=", ">", ">=", "==", "!="].contains(&s) => s,
            other => {
                return Err(format!(
                    "wanted a comparison (< <= > >= == !=), found {}",
                    show(other.as_ref())
                ));
            }
        };
        let right = self.sum()?;
        Ok(Expr::Cmp(left, op, right))
    }
    fn sum(&mut self) -> Result<Num, String> {
        let mut left = self.term()?;
        loop {
            if self.eat_sym("+") {
                left = Num::Bin(Box::new(left), '+', Box::new(self.term()?));
            } else if self.eat_sym("-") {
                left = Num::Bin(Box::new(left), '-', Box::new(self.term()?));
            } else {
                return Ok(left);
            }
        }
    }
    fn term(&mut self) -> Result<Num, String> {
        let mut left = self.atom()?;
        loop {
            if self.eat_sym("*") {
                left = Num::Bin(Box::new(left), '*', Box::new(self.atom()?));
            } else if self.eat_sym("/") {
                left = Num::Bin(Box::new(left), '/', Box::new(self.atom()?));
            } else {
                return Ok(left);
            }
        }
    }
    fn atom(&mut self) -> Result<Num, String> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(Num::Lit(n)),
            Some(Tok::Sym("-")) => Ok(Num::Neg(Box::new(self.atom()?))),
            Some(Tok::Sym("(")) => {
                let n = self.sum()?;
                if !self.eat_sym(")") {
                    return Err("a ( without its )".into());
                }
                Ok(n)
            }
            Some(Tok::Word(w)) if w == "time" => Ok(Num::Time),
            Some(Tok::Word(w)) if w == "dist" => {
                if !self.eat_sym("(") {
                    return Err("dist wants (a, b)".into());
                }
                let a = self.word("an id")?;
                if !self.eat_sym(",") {
                    return Err("dist wants (a, b)".into());
                }
                let b = self.word("an id")?;
                if !self.eat_sym(")") {
                    return Err("dist wants (a, b)".into());
                }
                Ok(Num::Dist(a, b))
            }
            Some(Tok::Word(id)) => {
                if !self.eat_sym(".") {
                    return Err(format!("{id}: wanted {id}.<quantity>"));
                }
                let q = self.word("a quantity")?;
                Ok(Num::Get(id, q))
            }
            other => Err(format!("wanted a value, found {}", show(other.as_ref()))),
        }
    }
}

fn leak(s: &str) -> &'static str {
    match s {
        "(" => "(",
        ")" => ")",
        "," => ",",
        "." => ".",
        "+" => "+",
        "-" => "-",
        "*" => "*",
        "/" => "/",
        _ => "",
    }
}

fn show(t: Option<&Tok>) -> String {
    match t {
        None => "the end".into(),
        Some(Tok::Num(n)) => n.to_string(),
        Some(Tok::Word(w)) => format!("{w:?}"),
        Some(Tok::Sym(s)) => format!("{s:?}"),
    }
}

/// What a condition reads from the world.
pub trait Measure {
    fn time(&self) -> f32;
    fn get(&self, id: &str, quantity: &str) -> f32;
    fn dist(&self, a: &str, b: &str) -> f32;
}

impl Num {
    fn eval(&self, m: &dyn Measure) -> f32 {
        match self {
            Num::Lit(n) => *n,
            Num::Time => m.time(),
            Num::Get(id, q) => m.get(id, q),
            Num::Dist(a, b) => m.dist(a, b),
            Num::Neg(n) => -n.eval(m),
            Num::Bin(a, op, b) => {
                let (a, b) = (a.eval(m), b.eval(m));
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    _ => a / b,
                }
            }
        }
    }

    fn leaves(&self, out: &mut Vec<Num>) {
        match self {
            Num::Lit(_) => {}
            Num::Neg(n) => n.leaves(out),
            Num::Bin(a, _, b) => {
                a.leaves(out);
                b.leaves(out);
            }
            other => out.push(other.clone()),
        }
    }

    fn name(&self) -> String {
        match self {
            Num::Time => "time".into(),
            Num::Get(id, q) => format!("{id}.{q}"),
            Num::Dist(a, b) => format!("dist({a}, {b})"),
            _ => String::new(),
        }
    }
}

impl Expr {
    pub fn parse(s: &str) -> Result<Expr, String> {
        let mut p = Parser {
            toks: lex(s)?,
            at: 0,
        };
        let e = p.or()?;
        if p.at < p.toks.len() {
            return Err(format!(
                "unexpected {} after a whole condition",
                show(p.peek())
            ));
        }
        Ok(e)
    }

    pub fn eval(&self, m: &dyn Measure) -> bool {
        match self {
            Expr::Cmp(a, op, b) => {
                let (a, b) = (a.eval(m), b.eval(m));
                match *op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    ">=" => a >= b,
                    "==" => (a - b).abs() < 1e-6,
                    _ => (a - b).abs() >= 1e-6,
                }
            }
            Expr::And(a, b) => a.eval(m) && b.eval(m),
            Expr::Or(a, b) => a.eval(m) || b.eval(m),
        }
    }

    fn nums(&self, out: &mut Vec<Num>) {
        match self {
            Expr::Cmp(a, _, b) => {
                a.leaves(out);
                b.leaves(out);
            }
            Expr::And(a, b) | Expr::Or(a, b) => {
                a.nums(out);
                b.nums(out);
            }
        }
    }

    /// The measured values the condition reads, as `name = value`, for a report.
    pub fn values(&self, m: &dyn Measure) -> String {
        let mut leaves = Vec::new();
        self.nums(&mut leaves);
        let mut seen = Vec::new();
        let mut parts = Vec::new();
        for n in leaves {
            let name = n.name();
            if seen.contains(&name) {
                continue;
            }
            parts.push(format!("{name} = {:.2}", n.eval(m)));
            seen.push(name);
        }
        parts.join(", ")
    }

    /// Ids and quantities the scenario has no such thing for.
    pub fn problems(&self, scenario: &Scenario) -> Vec<String> {
        let mut leaves = Vec::new();
        self.nums(&mut leaves);
        let mut out = Vec::new();
        for n in leaves {
            match n {
                Num::Get(id, q) => match scenario.thing(&id) {
                    None => out.push(format!("{id}: no such body or prop")),
                    Some(Thing::Body) if !BODY_QUANTITIES.contains(&q.as_str()) => out.push(
                        format!("{id}.{q}: a body has {}", BODY_QUANTITIES.join(", ")),
                    ),
                    Some(Thing::Rope) if !crate::rope::ROPE_QUANTITIES.contains(&q.as_str()) => out
                        .push(format!(
                            "{id}.{q}: a rope has {}",
                            crate::rope::ROPE_QUANTITIES.join(", ")
                        )),
                    Some(Thing::Vehicle)
                        if !crate::vehicle::VEHICLE_QUANTITIES.contains(&q.as_str()) =>
                    {
                        out.push(format!(
                            "{id}.{q}: a vehicle has {}",
                            crate::vehicle::VEHICLE_QUANTITIES.join(", ")
                        ))
                    }
                    Some(Thing::Prop) if !PROP_QUANTITIES.contains(&q.as_str()) => out.push(
                        format!("{id}.{q}: a prop has {}", PROP_QUANTITIES.join(", ")),
                    ),
                    _ => {}
                },
                Num::Dist(a, b) => {
                    for id in [a, b] {
                        if matches!(scenario.thing(&id), None | Some(Thing::Rope)) {
                            out.push(format!("dist: {id}: no such body, prop or vehicle"));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;
    impl Measure for Fake {
        fn time(&self) -> f32 {
            3.0
        }
        fn get(&self, id: &str, q: &str) -> f32 {
            match (id, q) {
                ("z", "upright") => 0.9,
                ("wall", "travelled") => 0.5,
                _ => 0.0,
            }
        }
        fn dist(&self, _: &str, _: &str) -> f32 {
            2.0
        }
    }

    #[test]
    fn conditions_parse_and_evaluate() {
        let e = Expr::parse("z.upright > 0.8 and (wall.travelled < 0.1 or dist(z, wall) >= 2)")
            .unwrap();
        assert!(e.eval(&Fake));
        assert_eq!(
            e.values(&Fake),
            "z.upright = 0.90, wall.travelled = 0.50, dist(z, wall) = 2.00"
        );
        assert!(!Expr::parse("time * 2 - 1 < 4").unwrap().eval(&Fake));
        assert!(Expr::parse("-z.upright <= -0.9").unwrap().eval(&Fake));
        assert!(Expr::parse("z.upright >").is_err());
        assert!(Expr::parse("z.upright > 1 2").is_err());
        assert!(Expr::parse("z > 1").is_err());
        assert_eq!(When::parse("by 2.5").unwrap(), When::By(2.5));
        assert_eq!(When::parse("from 2s").unwrap(), When::From(2.0));
        assert!(When::parse("soon").is_err());
    }
}
