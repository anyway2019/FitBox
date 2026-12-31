//! A bounded arithmetic language for scalar record channels. No scripting
//! engine, I/O, dynamic dispatch to user functions or interpolation.
use std::str::FromStr;
use thiserror::Error;

use crate::{metrics, Activity, Record};

pub const MAX_FIELDS: usize = 8;

#[derive(Debug, Clone)]
pub struct Formula {
    id: String,
    unit: String,
    expression: String,
    tree: Expr,
}

#[derive(Debug, Error, PartialEq, Eq, Clone, Copy)]
pub enum FormulaError {
    #[error(
        "expected name[unit]=expression (unit optional, ASCII identifier up to 32 characters)"
    )]
    Name,
    #[error("unknown channel or unsupported expression")]
    Syntax,
    #[error("formula is too long or too deeply nested")]
    Size,
    #[error("a field with this name already exists")]
    Duplicate,
    #[error("at most eight custom fields are allowed")]
    Limit,
}

impl FromStr for Formula {
    type Err = FormulaError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (head, expression) = text.split_once('=').ok_or(FormulaError::Name)?;
        let (id, unit) = if let Some((name, rest)) = head.trim().split_once('[') {
            let unit = rest.strip_suffix(']').ok_or(FormulaError::Name)?;
            if unit.is_empty()
                || unit.len() > 24
                || !unit
                    .chars()
                    .all(|c| c.is_alphanumeric() || "%°/._·-".contains(c))
            {
                return Err(FormulaError::Name);
            }
            (name.trim(), unit)
        } else {
            (head.trim(), "")
        };
        if !valid_id(id) {
            return Err(FormulaError::Name);
        }
        let expression = expression.trim();
        let tree = Expr::parse(expression)?;
        Ok(Self {
            id: id.into(),
            unit: unit.into(),
            expression: expression.into(),
            tree,
        })
    }
}

pub(super) fn valid_id(id: &str) -> bool {
    id.len() <= 32
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Formula {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn unit(&self) -> &str {
        &self.unit
    }
    pub fn expression(&self) -> &str {
        &self.expression
    }
    pub fn channel_id(&self) -> String {
        format!("derived:{}", self.id)
    }

    pub fn add_to(self, fields: &mut Vec<Self>) -> Result<(), FormulaError> {
        if fields.iter().any(|f| f.id == self.id) {
            return Err(FormulaError::Duplicate);
        }
        if fields.len() >= MAX_FIELDS {
            return Err(FormulaError::Limit);
        }
        fields.push(self);
        Ok(())
    }

    /// Exactly one optional value for each input record, including irregular samples.
    pub fn evaluate(&self, activity: &Activity) -> Vec<Option<f64>> {
        let grade = self.tree.uses_grade().then(|| {
            if activity.sessions.len() <= 1 {
                return metrics::grade_series(&activity.records, 30.);
            }
            let mut values = vec![None; activity.records.len()];
            for s in &activity.sessions {
                if let Some(records) = activity.records.get(s.record_start..s.record_end) {
                    values[s.record_start..s.record_end]
                        .copy_from_slice(&metrics::grade_series(records, 30.));
                }
            }
            values
        });
        let kg = activity.weight_kg.filter(|v| *v > 0.);
        activity
            .records
            .iter()
            .enumerate()
            .map(|(i, r)| self.tree.value(r, kg, grade.as_ref().and_then(|g| g[i])))
            .collect()
    }
}

#[derive(Debug, Clone)]
pub(super) enum Expr {
    Number(f64),
    Channel(&'static str),
    Developer(u8, u8),
    Binary(u8, Box<Expr>, Box<Expr>),
}

impl Expr {
    pub(super) fn parse(expression: &str) -> Result<Self, FormulaError> {
        if expression.len() > 160 {
            return Err(FormulaError::Size);
        }
        let mut parser = Parser(expression.as_bytes());
        let tree = parser.expr(0, 0)?;
        if parser.peek().is_some() {
            return Err(FormulaError::Syntax);
        }
        Ok(tree)
    }

    fn uses_grade(&self) -> bool {
        match self {
            Self::Channel("grade") => true,
            Self::Binary(_, a, b) => a.uses_grade() || b.uses_grade(),
            _ => false,
        }
    }

    fn value(&self, r: &Record, kg: Option<f64>, grade: Option<f64>) -> Option<f64> {
        let result = match self {
            Self::Number(n) => *n,
            Self::Channel(name) => match *name {
                "power" => r.power?,
                "speed" => r.speed?,
                "heart_rate" => r.heart_rate?,
                "distance" => r.distance?,
                "cadence" => r.cadence?,
                "altitude" => r.altitude?,
                "temperature" => r.temperature?,
                "weight_kg" => kg?,
                "grade" => grade?,
                _ => return None,
            },
            Self::Developer(index, field) => {
                let mut samples = r.developer_fields.iter().filter(|s| {
                    s.developer_data_index == Some(*index)
                        && s.field_definition_number == Some(*field)
                });
                let value = samples.next()?.value;
                if samples.next().is_some() {
                    return None;
                }
                value
            }
            Self::Binary(op, a, b) => {
                let left = a.value(r, kg, grade)?;
                let right = b.value(r, kg, grade)?;
                match op {
                    b'+' => left + right,
                    b'-' => left - right,
                    b'*' => left * right,
                    b'/' if right != 0. => left / right,
                    _ => return None,
                }
            }
        };
        result.is_finite().then_some(result)
    }
}

struct Parser<'a>(&'a [u8]);

impl<'a> Parser<'a> {
    fn peek(&mut self) -> Option<u8> {
        self.0 = self.0.trim_ascii_start();
        self.0.first().copied()
    }

    fn take(&mut self, c: u8) -> Result<(), FormulaError> {
        if self.peek() != Some(c) {
            return Err(FormulaError::Syntax);
        }
        self.0 = &self.0[1..];
        Ok(())
    }

    fn token(&mut self, accept: impl Fn(u8) -> bool) -> &'a str {
        self.peek();
        let len = self.0.iter().take_while(|&&b| accept(b)).count();
        let (token, rest) = self.0.split_at(len);
        self.0 = rest;
        // Only ASCII bytes satisfy the token predicates.
        std::str::from_utf8(token).unwrap_or_default()
    }

    fn index(&mut self) -> Result<u8, FormulaError> {
        self.token(|c| c.is_ascii_digit())
            .parse()
            .map_err(|_| FormulaError::Syntax)
    }

    fn expr(&mut self, precedence: u8, depth: u8) -> Result<Expr, FormulaError> {
        if depth > 24 {
            return Err(FormulaError::Size);
        }
        let mut left = match self.peek().ok_or(FormulaError::Syntax)? {
            b'(' => {
                self.take(b'(')?;
                let inner = self.expr(0, depth + 1)?;
                self.take(b')')?;
                inner
            }
            b'-' => {
                self.take(b'-')?;
                Expr::Binary(
                    b'-',
                    Box::new(Expr::Number(0.)),
                    Box::new(self.expr(3, depth + 1)?),
                )
            }
            b'0'..=b'9' | b'.' => {
                let number = self.token(|c| c.is_ascii_digit() || c == b'.');
                Expr::Number(
                    number
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or(FormulaError::Syntax)?,
                )
            }
            _ => {
                let name = self.token(|c| c.is_ascii_alphabetic() || c == b'_');
                if name == "dev" {
                    self.take(b'(')?;
                    let index = self.index()?;
                    self.take(b',')?;
                    let field = self.index()?;
                    self.take(b')')?;
                    Expr::Developer(index, field)
                } else {
                    let channel = [
                        "power",
                        "heart_rate",
                        "cadence",
                        "distance",
                        "speed",
                        "temperature",
                        "altitude",
                        "weight_kg",
                        "grade",
                    ]
                    .into_iter()
                    .find(|&c| c == name)
                    .ok_or(FormulaError::Syntax)?;
                    if channel == "grade" && self.peek() == Some(b'(') {
                        self.0 = self.0.strip_prefix(b"(30m)").ok_or(FormulaError::Syntax)?;
                    }
                    Expr::Channel(channel)
                }
            }
        };
        while let Some(op) = self.peek() {
            let level = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                _ => break,
            };
            if level < precedence {
                break;
            }
            self.take(op)?;
            left = Expr::Binary(
                op,
                Box::new(left),
                Box::new(self.expr(level + 1, depth + 1)?),
            );
        }
        Ok(left)
    }
}
