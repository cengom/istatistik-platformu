//! Formülle sütun hesaplama ("hesap makinesi").
//!
//! Dil küçüktür ve satır satır çalışır:
//!
//! - Sayılar, `"metin"`, sütun adları. Boşluk ya da işaret içeren sütun adı
//!   tek tırnak (`'Sıcaklık (°C)'`) veya köşeli parantez (`[Sıcaklık (°C)]`)
//!   içinde yazılır. Ad eşleşmesi büyük/küçük harf duyarsızdır.
//! - İşleçler (öncelik sırasıyla): `^`; tekli `-`; `*` `/`; `+` `-`;
//!   `=` `<>` `<` `<=` `>` `>=`; `değil`/`not`; `ve`/`and`; `veya`/`or`.
//!   Karşılaştırma ve mantık sonuçları 1 (doğru) ya da 0 (yanlış) sayısıdır.
//! - Satır fonksiyonları: `abs`, `sqrt`, `exp`, `ln`, `log10`, `round(x; d)`,
//!   `floor`, `ceil`, `sign`, `if(koşul; a; b)`, `ismissing(x)`, `row()`.
//! - Sütun özetleri (tüm sütun üzerinden tek değer, her satıra yayılır):
//!   `mean`, `sum`, `std` (payda n − 1), `min`, `max`, `median`, `n`,
//!   `nmissing`. Örnek: `(Çap - mean(Çap)) / std(Çap)`.
//! - Türkçe eş adlar: `mutlak`, `karekök`, `yuvarla`, `eğer`, `eksikmi`,
//!   `satır`, `ortalama`, `toplam`, `stdsapma`, `enküçük`, `enbüyük`,
//!   `medyan`, `say`, `eksiksay`.
//!
//! Ondalık ayırıcı virgülse argümanlar `;` ile ayrılır; noktaysa `,` ya da
//! `;`. Eksik değer işlemlere yayılır. Tanımsız sonuçlar (sıfıra bölme,
//! negatif sayının karekökü, sıfır ya da negatifin logaritması) eksik olur ve
//! sayıları bildirilir.

use serde::{Deserialize, Serialize};

use crate::data::{ColumnData, Worksheet};
use crate::descriptive::{mean, percentile_sorted, std_dev};
use crate::error::{StatError, StatResult};
use crate::manipulate::{Decimal, format_number};
use crate::numeric::sum;

/// Formül hatasının nedeni (arayüz bu koda göre mesaj gösterir).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormulaReason {
    /// Beklenmeyen karakter ya da simge.
    Unexpected,
    /// Formül eksik bitti (ör. kapanmayan parantez).
    Incomplete,
    /// Bu adda sütun yok.
    UnknownColumn,
    /// Bu adda fonksiyon yok.
    UnknownFunction,
    /// Fonksiyona yanlış sayıda argüman verildi.
    Arguments,
    /// Metin, sayı beklenen yerde kullanıldı.
    TextInArithmetic,
}

fn fail<T>(position: usize, reason: FormulaReason, token: &str) -> StatResult<T> {
    Err(StatError::Formula {
        position: position + 1,
        reason,
        token: token.to_string(),
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    /// Tırnaklı ya da köşeli parantezli sütun adı.
    Quoted(String),
    Op(&'static str),
    LParen,
    RParen,
    Sep,
}

fn lex(src: &str, decimal: Decimal) -> StatResult<Vec<(Tok, usize)>> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit()
            || ((c == '.' || (c == ',' && decimal == Decimal::Comma))
                && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()))
        {
            let mut s = String::new();
            let mut seen_point = false;
            while i < chars.len() {
                let d = chars[i];
                let is_point = d == '.' || (d == ',' && decimal == Decimal::Comma);
                if d.is_ascii_digit() {
                    s.push(d);
                } else if is_point
                    && !seen_point
                    && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())
                {
                    seen_point = true;
                    s.push('.');
                } else if (d == 'e' || d == 'E')
                    && chars
                        .get(i + 1)
                        .is_some_and(|d| d.is_ascii_digit() || *d == '-' || *d == '+')
                {
                    s.push('e');
                    i += 1;
                    s.push(chars[i]);
                } else {
                    break;
                }
                i += 1;
            }
            match s.parse::<f64>() {
                Ok(x) => out.push((Tok::Num(x), start)),
                Err(_) => return fail(start, FormulaReason::Unexpected, &s),
            }
            continue;
        }
        if c == '"' || c == '\'' || c == '[' {
            let close = if c == '[' { ']' } else { c };
            let mut s = String::new();
            i += 1;
            while i < chars.len() && chars[i] != close {
                s.push(chars[i]);
                i += 1;
            }
            if i >= chars.len() {
                return fail(start, FormulaReason::Incomplete, &c.to_string());
            }
            i += 1;
            out.push((
                if c == '"' {
                    Tok::Str(s)
                } else {
                    Tok::Quoted(s)
                },
                start,
            ));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut s = String::new();
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                s.push(chars[i]);
                i += 1;
            }
            out.push((Tok::Ident(s), start));
            continue;
        }
        let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
        let op2 = match two.as_str() {
            "<=" => Some("<="),
            ">=" => Some(">="),
            "<>" | "!=" => Some("<>"),
            "==" => Some("="),
            _ => None,
        };
        if let Some(op) = op2 {
            out.push((Tok::Op(op), start));
            i += 2;
            continue;
        }
        let tok = match c {
            '+' => Tok::Op("+"),
            '-' | '−' => Tok::Op("-"),
            '*' | '×' => Tok::Op("*"),
            '/' => Tok::Op("/"),
            '^' => Tok::Op("^"),
            '=' => Tok::Op("="),
            '<' => Tok::Op("<"),
            '>' => Tok::Op(">"),
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            ';' => Tok::Sep,
            ',' if decimal == Decimal::Dot => Tok::Sep,
            _ => return fail(start, FormulaReason::Unexpected, &c.to_string()),
        };
        out.push((tok, start));
        i += 1;
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func {
    Abs,
    Sqrt,
    Exp,
    Ln,
    Log10,
    Round,
    Floor,
    Ceil,
    Sign,
    If,
    IsMissing,
    Row,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Agg {
    Mean,
    Sum,
    Std,
    Min,
    Max,
    Median,
    N,
    NMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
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
enum Node {
    Num(f64),
    Str(String),
    Column(usize),
    Neg(Box<Node>),
    Not(Box<Node>),
    Bin(Bin, Box<Node>, Box<Node>),
    Call(Func, Vec<Node>),
    Agg(Agg, Box<Node>),
    /// Önceden hesaplanmış sütun özeti.
    Const(Option<f64>),
}

fn lookup_function(name: &str) -> Option<Result<Func, Agg>> {
    let lower = name.to_lowercase();
    Some(match lower.as_str() {
        "abs" | "mutlak" => Ok(Func::Abs),
        "sqrt" | "karekök" | "karekok" => Ok(Func::Sqrt),
        "exp" => Ok(Func::Exp),
        "ln" => Ok(Func::Ln),
        "log10" | "log" => Ok(Func::Log10),
        "round" | "yuvarla" => Ok(Func::Round),
        "floor" | "taban" => Ok(Func::Floor),
        "ceil" | "tavan" => Ok(Func::Ceil),
        "sign" | "işaret" => Ok(Func::Sign),
        "if" | "eğer" | "eger" => Ok(Func::If),
        "ismissing" | "eksikmi" => Ok(Func::IsMissing),
        "row" | "satır" | "satir" => Ok(Func::Row),
        "mean" | "ortalama" => Err(Agg::Mean),
        "sum" | "toplam" => Err(Agg::Sum),
        "std" | "stdev" | "stdsapma" => Err(Agg::Std),
        "min" | "enküçük" | "enkucuk" => Err(Agg::Min),
        "max" | "enbüyük" | "enbuyuk" => Err(Agg::Max),
        "median" | "medyan" => Err(Agg::Median),
        "n" | "count" | "say" => Err(Agg::N),
        "nmissing" | "eksiksay" => Err(Agg::NMissing),
        _ => return None,
    })
}

fn arity(f: Func) -> (usize, usize) {
    match f {
        Func::Row => (0, 0),
        Func::Round => (1, 2),
        Func::If => (3, 3),
        _ => (1, 1),
    }
}

struct Parser<'a> {
    toks: Vec<(Tok, usize)>,
    pos: usize,
    end: usize,
    ws: &'a Worksheet,
}

fn keyword(t: &Tok, words: &[&str]) -> bool {
    matches!(t, Tok::Ident(s) if words.contains(&s.to_lowercase().as_str()))
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|(t, _)| t)
    }

    fn at(&self) -> usize {
        self.toks.get(self.pos).map_or(self.end, |(_, p)| *p)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).map(|(t, _)| t.clone());
        self.pos += 1;
        t
    }

    fn unexpected<T>(&self) -> StatResult<T> {
        match self.toks.get(self.pos) {
            None => fail(self.end, FormulaReason::Incomplete, ""),
            Some((t, p)) => fail(*p, FormulaReason::Unexpected, &describe(t)),
        }
    }

    fn column(&self, name: &str, at: usize) -> StatResult<Node> {
        let want = name.trim().to_lowercase();
        match self
            .ws
            .columns
            .iter()
            .position(|c| c.name.trim().to_lowercase() == want)
        {
            Some(i) => Ok(Node::Column(i)),
            None => fail(at, FormulaReason::UnknownColumn, name),
        }
    }

    fn or(&mut self) -> StatResult<Node> {
        let mut l = self.and()?;
        while self.peek().is_some_and(|t| keyword(t, &["veya", "or"])) {
            self.pos += 1;
            l = Node::Bin(Bin::Or, Box::new(l), Box::new(self.and()?));
        }
        Ok(l)
    }

    fn and(&mut self) -> StatResult<Node> {
        let mut l = self.not()?;
        while self.peek().is_some_and(|t| keyword(t, &["ve", "and"])) {
            self.pos += 1;
            l = Node::Bin(Bin::And, Box::new(l), Box::new(self.not()?));
        }
        Ok(l)
    }

    fn not(&mut self) -> StatResult<Node> {
        if self
            .peek()
            .is_some_and(|t| keyword(t, &["değil", "degil", "not"]))
        {
            self.pos += 1;
            return Ok(Node::Not(Box::new(self.not()?)));
        }
        self.cmp()
    }

    fn cmp(&mut self) -> StatResult<Node> {
        let l = self.add()?;
        let op = match self.peek() {
            Some(Tok::Op("=")) => Bin::Eq,
            Some(Tok::Op("<>")) => Bin::Ne,
            Some(Tok::Op("<")) => Bin::Lt,
            Some(Tok::Op("<=")) => Bin::Le,
            Some(Tok::Op(">")) => Bin::Gt,
            Some(Tok::Op(">=")) => Bin::Ge,
            _ => return Ok(l),
        };
        self.pos += 1;
        Ok(Node::Bin(op, Box::new(l), Box::new(self.add()?)))
    }

    fn add(&mut self) -> StatResult<Node> {
        let mut l = self.mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op("+")) => Bin::Add,
                Some(Tok::Op("-")) => Bin::Sub,
                _ => return Ok(l),
            };
            self.pos += 1;
            l = Node::Bin(op, Box::new(l), Box::new(self.mul()?));
        }
    }

    fn mul(&mut self) -> StatResult<Node> {
        let mut l = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op("*")) => Bin::Mul,
                Some(Tok::Op("/")) => Bin::Div,
                _ => return Ok(l),
            };
            self.pos += 1;
            l = Node::Bin(op, Box::new(l), Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> StatResult<Node> {
        match self.peek() {
            Some(Tok::Op("-")) => {
                self.pos += 1;
                Ok(Node::Neg(Box::new(self.unary()?)))
            }
            Some(Tok::Op("+")) => {
                self.pos += 1;
                self.unary()
            }
            _ => self.pow(),
        }
    }

    /// `^` sağdan birleşir ve tekli eksiden önce gelir: -2^2 = -4.
    fn pow(&mut self) -> StatResult<Node> {
        let base = self.primary()?;
        if self.peek() == Some(&Tok::Op("^")) {
            self.pos += 1;
            let exp = self.unary()?;
            return Ok(Node::Bin(Bin::Pow, Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn primary(&mut self) -> StatResult<Node> {
        let at = self.at();
        match self.next() {
            Some(Tok::Num(x)) => Ok(Node::Num(x)),
            Some(Tok::Str(s)) => Ok(Node::Str(s)),
            Some(Tok::Quoted(s)) => self.column(&s, at),
            Some(Tok::LParen) => {
                let e = self.or()?;
                if self.next() != Some(Tok::RParen) {
                    self.pos -= 1;
                    return self.unexpected();
                }
                Ok(e)
            }
            Some(Tok::Ident(name)) => {
                if self.peek() != Some(&Tok::LParen) {
                    return self.column(&name, at);
                }
                let Some(f) = lookup_function(&name) else {
                    return fail(at, FormulaReason::UnknownFunction, &name);
                };
                self.pos += 1;
                let mut args = Vec::new();
                if self.peek() != Some(&Tok::RParen) {
                    loop {
                        args.push(self.or()?);
                        match self.next() {
                            Some(Tok::Sep) => continue,
                            Some(Tok::RParen) => break,
                            _ => {
                                self.pos -= 1;
                                return self.unexpected();
                            }
                        }
                    }
                } else {
                    self.pos += 1;
                }
                match f {
                    Ok(func) => {
                        let (lo, hi) = arity(func);
                        if args.len() < lo || args.len() > hi {
                            return fail(at, FormulaReason::Arguments, &name);
                        }
                        Ok(Node::Call(func, args))
                    }
                    Err(agg) => {
                        if args.len() != 1 {
                            return fail(at, FormulaReason::Arguments, &name);
                        }
                        Ok(Node::Agg(agg, Box::new(args.pop().unwrap())))
                    }
                }
            }
            _ => {
                self.pos -= 1;
                self.unexpected()
            }
        }
    }
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Num(x) => format!("{x}"),
        Tok::Str(s) => format!("\"{s}\""),
        Tok::Ident(s) | Tok::Quoted(s) => s.clone(),
        Tok::Op(o) => o.to_string(),
        Tok::LParen => "(".into(),
        Tok::RParen => ")".into(),
        Tok::Sep => ";".into(),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Val {
    Num(f64),
    Text(String),
    Missing,
}

struct Ctx<'a> {
    cols: Vec<&'a ColumnData>,
    /// Tanımsız sonuç sayısı (yalnız satır değerlendirmesinde artar).
    undefined: usize,
}

impl Ctx<'_> {
    fn cell(&self, col: usize, row: usize) -> Val {
        match self.cols[col] {
            ColumnData::Numeric(v) => v.get(row).copied().flatten().map_or(Val::Missing, Val::Num),
            ColumnData::Text(v) => v
                .get(row)
                .cloned()
                .flatten()
                .map_or(Val::Missing, Val::Text),
            ColumnData::Date(v) => v
                .get(row)
                .copied()
                .flatten()
                .map_or(Val::Missing, |d| Val::Num(d as f64)),
        }
    }

    fn defined(&mut self, x: f64) -> Val {
        if x.is_finite() {
            Val::Num(x)
        } else {
            self.undefined += 1;
            Val::Missing
        }
    }

    fn num(v: Val) -> StatResult<Option<f64>> {
        match v {
            Val::Num(x) => Ok(Some(x)),
            Val::Missing => Ok(None),
            Val::Text(s) => fail(0, FormulaReason::TextInArithmetic, &s),
        }
    }

    fn eval(&mut self, n: &Node, row: usize) -> StatResult<Val> {
        let bool_val = |b: bool| Val::Num(if b { 1.0 } else { 0.0 });
        Ok(match n {
            Node::Num(x) => Val::Num(*x),
            Node::Str(s) => Val::Text(s.clone()),
            Node::Const(v) => v.map_or(Val::Missing, Val::Num),
            Node::Column(c) => self.cell(*c, row),
            Node::Neg(a) => match Self::num(self.eval(a, row)?)? {
                Some(x) => Val::Num(-x),
                None => Val::Missing,
            },
            Node::Not(a) => match Self::num(self.eval(a, row)?)? {
                Some(x) => bool_val(x == 0.0),
                None => Val::Missing,
            },
            Node::Bin(op, a, b) => {
                let (x, y) = (self.eval(a, row)?, self.eval(b, row)?);
                use Bin::*;
                match op {
                    Eq | Ne | Lt | Le | Gt | Ge => {
                        let ord = match (&x, &y) {
                            (Val::Missing, _) | (_, Val::Missing) => return Ok(Val::Missing),
                            (Val::Num(p), Val::Num(q)) => p.partial_cmp(q),
                            (Val::Text(p), Val::Text(q)) => Some(p.trim().cmp(q.trim())),
                            // Metin ile sayı hiçbir zaman eşit değildir.
                            _ => None,
                        };
                        use std::cmp::Ordering::*;
                        bool_val(match op {
                            Eq => ord == Some(Equal),
                            Ne => ord != Some(Equal),
                            Lt => ord == Some(Less),
                            Le => matches!(ord, Some(Less | Equal)),
                            Gt => ord == Some(Greater),
                            Ge => matches!(ord, Some(Greater | Equal)),
                            _ => unreachable!(),
                        })
                    }
                    _ => {
                        let (Some(p), Some(q)) = (Self::num(x)?, Self::num(y)?) else {
                            return Ok(Val::Missing);
                        };
                        match op {
                            Add => self.defined(p + q),
                            Sub => self.defined(p - q),
                            Mul => self.defined(p * q),
                            Div => self.defined(p / q),
                            Pow => self.defined(p.powf(q)),
                            And => bool_val(p != 0.0 && q != 0.0),
                            Or => bool_val(p != 0.0 || q != 0.0),
                            _ => unreachable!(),
                        }
                    }
                }
            }
            Node::Call(f, args) => {
                match f {
                    Func::Row => return Ok(Val::Num(row as f64 + 1.0)),
                    Func::IsMissing => {
                        return Ok(bool_val(self.eval(&args[0], row)? == Val::Missing));
                    }
                    Func::If => {
                        return match Self::num(self.eval(&args[0], row)?)? {
                            None => Ok(Val::Missing),
                            Some(c) if c != 0.0 => self.eval(&args[1], row),
                            Some(_) => self.eval(&args[2], row),
                        };
                    }
                    _ => {}
                }
                let Some(x) = Self::num(self.eval(&args[0], row)?)? else {
                    return Ok(Val::Missing);
                };
                match f {
                    Func::Abs => Val::Num(x.abs()),
                    Func::Sqrt => self.defined(if x < 0.0 { f64::NAN } else { x.sqrt() }),
                    Func::Exp => self.defined(x.exp()),
                    Func::Ln => self.defined(if x <= 0.0 { f64::NAN } else { x.ln() }),
                    Func::Log10 => self.defined(if x <= 0.0 { f64::NAN } else { x.log10() }),
                    Func::Floor => Val::Num(x.floor()),
                    Func::Ceil => Val::Num(x.ceil()),
                    Func::Sign => Val::Num(if x == 0.0 { 0.0 } else { x.signum() }),
                    Func::Round => {
                        let d = match args.get(1) {
                            None => 0.0,
                            Some(a) => match Self::num(self.eval(a, row)?)? {
                                Some(d) => d.trunc(),
                                None => return Ok(Val::Missing),
                            },
                        };
                        let p = 10f64.powi(d.clamp(-15.0, 15.0) as i32);
                        // Yarımlar sıfırdan uzağa yuvarlanır (2,5 → 3; −2,5 → −3).
                        // Önce 15 anlamlı basamağa yuvarlanır; böylece ikili
                        // gösterimde 234,4999... olan 2,345·100 de 235 olur
                        // (elektronik tablolardaki davranış).
                        let y: f64 = format!("{:.14e}", x * p).parse().unwrap_or(x * p);
                        self.defined(y.round() / p)
                    }
                    Func::Row | Func::IsMissing | Func::If => unreachable!(),
                }
            }
            Node::Agg(..) => unreachable!("özetler önceden hesaplanır"),
        })
    }
}

/// Sütun özetlerini bir kez hesaplayıp sabite çevirir.
fn fold(n: Node, ctx: &mut Ctx, rows: usize) -> StatResult<Node> {
    Ok(match n {
        Node::Agg(agg, inner) => {
            let inner = fold(*inner, ctx, rows)?;
            let mut present = Vec::new();
            let mut missing = 0usize;
            let saved = ctx.undefined;
            for r in 0..rows {
                match ctx.eval(&inner, r)? {
                    Val::Num(x) => present.push(x),
                    Val::Missing => missing += 1,
                    Val::Text(s) => return fail(0, FormulaReason::TextInArithmetic, &s),
                }
            }
            ctx.undefined = saved;
            let min = present.iter().copied().fold(f64::INFINITY, f64::min);
            let max = present.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let v = match agg {
                Agg::N => Some(present.len() as f64),
                Agg::NMissing => Some(missing as f64),
                _ if present.is_empty() => None,
                Agg::Mean => mean(&present).ok(),
                Agg::Sum => Some(sum(present.iter().copied())),
                Agg::Std => std_dev(&present).ok(),
                Agg::Min => Some(min),
                Agg::Max => Some(max),
                Agg::Median => {
                    present.sort_by(f64::total_cmp);
                    percentile_sorted(&present, 0.5).ok()
                }
            };
            Node::Const(v)
        }
        Node::Neg(a) => Node::Neg(Box::new(fold(*a, ctx, rows)?)),
        Node::Not(a) => Node::Not(Box::new(fold(*a, ctx, rows)?)),
        Node::Bin(op, a, b) => Node::Bin(
            op,
            Box::new(fold(*a, ctx, rows)?),
            Box::new(fold(*b, ctx, rows)?),
        ),
        Node::Call(f, args) => Node::Call(
            f,
            args.into_iter()
                .map(|a| fold(a, ctx, rows))
                .collect::<StatResult<_>>()?,
        ),
        other => other,
    })
}

/// Formülün yalnızca sabit ve özetlerden oluşup oluşmadığı (o zaman tek
/// satırlık sonuç değil, tüm satırlara aynı değer yazılır).
fn uses_rows(n: &Node) -> bool {
    match n {
        Node::Column(_) => true,
        Node::Call(Func::Row, _) => true,
        Node::Neg(a) | Node::Not(a) => uses_rows(a),
        // Özet tüm sütunu tek değere indirir.
        Node::Agg(..) => false,
        Node::Bin(_, a, b) => uses_rows(a) || uses_rows(b),
        Node::Call(_, args) => args.iter().any(uses_rows),
        Node::Num(_) | Node::Str(_) | Node::Const(_) => false,
    }
}

/// Formülü sayfanın her satırında değerlendirir. Sonuç: yeni sütunun verisi
/// ve tanımsız (eksik bırakılan) sonuç sayısı. Sütun başvurusu içermeyen
/// formül (ör. `mean(Çap)`) tek satırlık sonuç verir.
pub fn evaluate(
    ws: &Worksheet,
    formula: &str,
    decimal: Decimal,
) -> StatResult<(ColumnData, usize)> {
    let toks = lex(formula, decimal)?;
    let end = formula.chars().count();
    if toks.is_empty() {
        return fail(0, FormulaReason::Incomplete, "");
    }
    let mut p = Parser {
        toks,
        pos: 0,
        end,
        ws,
    };
    let ast = p.or()?;
    if p.pos < p.toks.len() {
        return p.unexpected();
    }
    let rows = if uses_rows(&ast) { ws.row_count() } else { 1 };
    let mut ctx = Ctx {
        cols: ws.columns.iter().map(|c| &c.data).collect(),
        undefined: 0,
    };
    let ast = fold(ast, &mut ctx, ws.row_count())?;
    let mut vals = Vec::with_capacity(rows);
    for r in 0..rows {
        vals.push(ctx.eval(&ast, r)?);
    }
    while vals.last() == Some(&Val::Missing) {
        vals.pop();
    }
    let data = if vals.iter().any(|v| matches!(v, Val::Text(_))) {
        ColumnData::Text(
            vals.into_iter()
                .map(|v| match v {
                    Val::Num(x) => Some(format_number(x, decimal)),
                    Val::Text(s) => Some(s),
                    Val::Missing => None,
                })
                .collect(),
        )
    } else {
        ColumnData::Numeric(
            vals.into_iter()
                .map(|v| match v {
                    Val::Num(x) => Some(x),
                    _ => None,
                })
                .collect(),
        )
    };
    Ok((data, ctx.undefined))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Column;

    fn ws() -> Worksheet {
        let mut ws = Worksheet::new("ws1", "S");
        ws.columns.push(Column::numeric(
            "x",
            "Çap",
            [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0].map(Some).to_vec(),
        ));
        ws.columns.push(Column::numeric(
            "y",
            "Sıcaklık (°C)",
            vec![Some(1.0), Some(0.0), None, Some(-4.0)],
        ));
        ws.columns.push(Column::text(
            "g",
            "Hat",
            ["A", "B", "A"]
                .iter()
                .map(|s| Some(s.to_string()))
                .collect(),
        ));
        ws
    }

    fn nums(f: &str, d: Decimal) -> (Vec<Option<f64>>, usize) {
        match evaluate(&ws(), f, d).unwrap() {
            (ColumnData::Numeric(v), u) => (v, u),
            other => panic!("sayı bekleniyordu: {other:?}"),
        }
    }

    fn reason(f: &str) -> (FormulaReason, usize, String) {
        match evaluate(&ws(), f, Decimal::Comma) {
            Err(StatError::Formula {
                reason,
                position,
                token,
            }) => (reason, position, token),
            other => panic!("hata bekleniyordu: {other:?}"),
        }
    }

    #[test]
    fn arithmetic_precedence() {
        // Ders kitabı öncelik kuralları: ^ sağdan birleşir, tekli eksiden önce.
        let one = |f: &str| nums(f, Decimal::Comma).0[0].unwrap();
        assert_eq!(one("1 + 2 * 3"), 7.0);
        assert_eq!(one("(1 + 2) * 3"), 9.0);
        assert_eq!(one("2 ^ 3 ^ 2"), 512.0);
        assert_eq!(one("-2 ^ 2"), -4.0);
        assert_eq!(one("10 / 4"), 2.5);
        assert_eq!(one("1,5 * 2"), 3.0);
        assert_eq!(nums("round(2.345, 2)", Decimal::Dot).0[0], Some(2.35));
        assert_eq!(one("yuvarla(2,5)"), 3.0);
        assert_eq!(one("round(-2,5)"), -3.0);
        assert_eq!(one("3 > 2 ve 1 = 1"), 1.0);
        assert_eq!(one("değil (3 > 2) veya 0"), 0.0);
    }

    #[test]
    fn standardize_with_column_summaries() {
        // Ders kitabı örneği: 2, 4, 4, 4, 5, 5, 7, 9 → ortalama 5,
        // std sapma √(32/7); z skorları manipulate::Standardize ile aynı.
        let (v, _) = nums("(Çap - ortalama(Çap)) / std(çap)", Decimal::Comma);
        let s = (32.0f64 / 7.0).sqrt();
        for (z, x) in v.iter().zip([2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]) {
            assert!((z.unwrap() - (x - 5.0) / s).abs() < 1e-14);
        }
        // Yalnız özet: tek satır.
        assert_eq!(nums("medyan(Çap)", Decimal::Comma).0, vec![Some(4.5)]);
        assert_eq!(
            nums("say('Sıcaklık (°C)')", Decimal::Comma).0,
            vec![Some(3.0)]
        );
        assert_eq!(
            nums("eksiksay([Sıcaklık (°C)])", Decimal::Comma).0,
            vec![Some(5.0)]
        );
    }

    #[test]
    fn missing_and_undefined_results() {
        let (v, u) = nums("ln('Sıcaklık (°C)') + 1", Decimal::Comma);
        // ln 1 = 0; ln 0 ve ln(−4) tanımsız; satır 3 zaten eksik.
        assert_eq!(v, vec![Some(1.0)]);
        assert_eq!(u, 2);
        let (v, u) = nums("1 / [Sıcaklık (°C)]", Decimal::Comma);
        assert_eq!(v, vec![Some(1.0), None, None, Some(-0.25)]);
        assert_eq!(u, 1);
        let (v, _) = nums("eğer(eksikmi([Sıcaklık (°C)]); 0; 1)", Decimal::Comma);
        assert_eq!(
            v,
            [1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0].map(Some).to_vec()
        );
        let (v, _) = nums("satır() * 10", Decimal::Comma);
        assert_eq!(v.len(), 8);
        assert_eq!(v[7], Some(80.0));
    }

    #[test]
    fn text_results_and_comparisons() {
        let (d, _) = evaluate(&ws(), "if(Hat = \"A\"; \"İyi\"; \"Kötü\")", Decimal::Comma).unwrap();
        assert_eq!(
            d,
            ColumnData::Text(vec![
                Some("İyi".into()),
                Some("Kötü".into()),
                Some("İyi".into())
            ])
        );
        let (v, _) = nums("Hat = \"B\"", Decimal::Comma);
        assert_eq!(v, vec![Some(0.0), Some(1.0), Some(0.0)]);
    }

    #[test]
    fn errors_point_at_the_problem() {
        assert_eq!(
            reason("Çap + Boy"),
            (FormulaReason::UnknownColumn, 7, "Boy".into())
        );
        assert_eq!(
            reason("kök(Çap)"),
            (FormulaReason::UnknownFunction, 1, "kök".into())
        );
        assert_eq!(reason("(Çap + 1").0, FormulaReason::Incomplete);
        assert_eq!(reason("Çap + * 2").0, FormulaReason::Unexpected);
        assert_eq!(reason("round(Çap; 1; 2)").0, FormulaReason::Arguments);
        assert_eq!(reason("Hat + 1").0, FormulaReason::TextInArithmetic);
        assert_eq!(reason("'Çap").0, FormulaReason::Incomplete);
        assert_eq!(reason("").0, FormulaReason::Incomplete);
    }
}
