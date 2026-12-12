use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::str::FromStr;

use serde::Deserializer;
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde_json::value::RawValue;

pub(super) const MAX_COLLECTION_ITEMS: usize = 100_000;
const MAX_DECIMAL_SCALE: u32 = 38;

/// Exact base-10 value used by host inputs and the pure evaluator.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct DecimalValue {
    coefficient: i128,
    scale: u32,
}

impl DecimalValue {
    /// Creates an exact decimal from an integer coefficient and decimal scale.
    ///
    /// # Errors
    ///
    /// Returns [`DecimalParseError`] when the normalized scale exceeds 38 digits.
    pub fn new(coefficient: i128, scale: u32) -> Result<Self, DecimalParseError> {
        let value = Self::from_parts(coefficient, scale).normalized();
        (value.scale <= MAX_DECIMAL_SCALE)
            .then_some(value)
            .ok_or(DecimalParseError)
    }

    /// Returns the signed integer coefficient.
    pub const fn coefficient(&self) -> i128 {
        self.coefficient
    }

    /// Returns the number of base-10 fractional digits.
    pub const fn scale(&self) -> u32 {
        self.scale
    }
    const fn from_parts(coefficient: i128, scale: u32) -> Self {
        Self { coefficient, scale }
    }

    fn normalized(mut self) -> Self {
        while self.scale > 0 && self.coefficient % 10 == 0 {
            self.coefficient /= 10;
            self.scale -= 1;
        }
        self
    }

    pub(super) fn checked_neg(&self) -> Option<Self> {
        Some(Self::from_parts(
            self.coefficient.checked_neg()?,
            self.scale,
        ))
    }

    pub(super) fn checked_add(&self, other: &Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        let left = scale_decimal(self.coefficient, scale.checked_sub(self.scale)?)?;
        let right = scale_decimal(other.coefficient, scale.checked_sub(other.scale)?)?;
        Some(Self::from_parts(left.checked_add(right)?, scale).normalized())
    }

    pub(super) fn checked_mul(&self, other: &Self) -> Option<Self> {
        let scale = self.scale.checked_add(other.scale)?;
        if scale > MAX_DECIMAL_SCALE {
            return None;
        }
        Some(Self::from_parts(self.coefficient.checked_mul(other.coefficient)?, scale).normalized())
    }

    pub(super) fn checked_mul_int(&self, other: i64) -> Option<Self> {
        Some(
            Self::from_parts(self.coefficient.checked_mul(i128::from(other))?, self.scale)
                .normalized(),
        )
    }

    pub(super) fn checked_cmp(&self, other: &Self) -> Option<Ordering> {
        let scale = self.scale.max(other.scale);
        let left = scale_decimal(self.coefficient, scale.checked_sub(self.scale)?)?;
        let right = scale_decimal(other.coefficient, scale.checked_sub(other.scale)?)?;
        Some(left.cmp(&right))
    }
}

fn scale_decimal(value: i128, places: u32) -> Option<i128> {
    value.checked_mul(10_i128.checked_pow(places)?)
}

impl fmt::Display for DecimalValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let negative = self.coefficient < 0;
        let digits = self.coefficient.unsigned_abs().to_string();
        if negative {
            formatter.write_str("-")?;
        }
        if self.scale == 0 {
            return formatter.write_str(&digits);
        }
        let scale = self.scale as usize;
        if digits.len() <= scale {
            formatter.write_str("0.")?;
            for _ in 0..scale - digits.len() {
                formatter.write_str("0")?;
            }
            formatter.write_str(&digits)
        } else {
            let split = digits.len() - scale;
            formatter.write_str(&digits[..split])?;
            formatter.write_str(".")?;
            formatter.write_str(&digits[split..])
        }
    }
}

/// A malformed or out-of-range exact decimal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecimalParseError;

impl fmt::Display for DecimalParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "expected an exact decimal with an i128 coefficient and at most 38 fractional digits",
        )
    }
}

impl Error for DecimalParseError {}

impl FromStr for DecimalValue {
    type Err = DecimalParseError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let (negative, raw) = raw
            .strip_prefix('-')
            .map_or((false, raw), |rest| (true, rest));
        let raw = raw.strip_prefix('+').unwrap_or(raw);
        let (mantissa, exponent) =
            raw.split_once(['e', 'E'])
                .map_or(Ok((raw, 0_i32)), |(mantissa, exponent)| {
                    exponent
                        .parse::<i32>()
                        .map(|exponent| (mantissa, exponent))
                        .map_err(|_| DecimalParseError)
                })?;
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if (whole.is_empty() && fraction.is_empty())
            || !whole.bytes().all(|byte| byte.is_ascii_digit())
            || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(DecimalParseError);
        }
        let mut digits = String::with_capacity(whole.len() + fraction.len());
        digits.push_str(if whole.is_empty() { "0" } else { whole });
        digits.push_str(fraction);
        let mut coefficient = digits.parse::<i128>().map_err(|_| DecimalParseError)?;
        if negative {
            coefficient = coefficient.checked_neg().ok_or(DecimalParseError)?;
        }
        let fraction_length = i32::try_from(fraction.len()).map_err(|_| DecimalParseError)?;
        let scale = fraction_length
            .checked_sub(exponent)
            .ok_or(DecimalParseError)?;
        if scale < 0 {
            Self::new(
                scale_decimal(coefficient, scale.unsigned_abs()).ok_or(DecimalParseError)?,
                0,
            )
        } else {
            Self::new(coefficient, scale as u32)
        }
    }
}

use super::type_catalog::EnumKey;
use crate::module::ModuleId;

/// A validated payload-free nominal enum value.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct EnumValue {
    module: ModuleId,
    type_name: String,
    variant: String,
}

impl EnumValue {
    pub(super) fn new(key: &EnumKey, variant: impl Into<String>) -> Self {
        Self {
            module: key.module,
            type_name: key.name.clone(),
            variant: variant.into(),
        }
    }

    pub(super) fn key(&self) -> EnumKey {
        EnumKey {
            module: self.module,
            name: self.type_name.clone(),
        }
    }

    /// Returns the declaring enum name.
    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    /// Returns the selected variant name.
    pub fn variant(&self) -> &str {
        &self.variant
    }
}

/// One immutable value accepted by a `params` declaration and the pure evaluator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputValue {
    /// UTF-8 string.
    String(String),
    /// Boolean.
    Bool(bool),
    /// Signed 64-bit integer.
    Int(i64),
    /// Exact base-10 decimal.
    Decimal(DecimalValue),
    /// A validated payload-free nominal enum value.
    Enum(EnumValue),
    /// An optional value. JSON `null` is represented as `None`.
    Option(Option<Box<InputValue>>),
    /// Ordered immutable values.
    List(Vec<InputValue>),
    /// Ordered immutable record fields. Repeated names are retained for diagnostics.
    Record(Vec<(String, InputValue)>),
}

impl InputValue {
    pub(super) fn kind_name(&self) -> &'static str {
        match self {
            Self::String(_) => "string",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Decimal(_) => "decimal",
            Self::Enum(_) => "enum",
            Self::Option(_) => "option",
            Self::List(_) => "list",
            Self::Record(_) => "record",
        }
    }

    pub(super) fn canonical_text(&self) -> Option<String> {
        match self {
            Self::String(value) => Some(value.clone()),
            Self::Int(value) => Some(value.to_string()),
            Self::Decimal(value) => Some(value.to_string()),
            Self::Enum(value) => Some(value.variant.clone()),
            Self::Option(Some(value)) => value.canonical_text(),
            Self::Bool(_) | Self::Option(None) | Self::List(_) | Self::Record(_) => None,
        }
    }

    pub(super) fn collection_item_count(&self) -> Option<usize> {
        match self {
            Self::String(_)
            | Self::Bool(_)
            | Self::Int(_)
            | Self::Decimal(_)
            | Self::Enum(_)
            | Self::Option(None) => Some(0),
            Self::Option(Some(value)) => value.collection_item_count(),
            Self::List(items) => items.iter().try_fold(items.len(), |count, item| {
                count.checked_add(item.collection_item_count()?)
            }),
            Self::Record(fields) => fields.iter().try_fold(fields.len(), |count, (_, value)| {
                count.checked_add(value.collection_item_count()?)
            }),
        }
    }
}

impl From<String> for InputValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for InputValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<bool> for InputValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for InputValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<DecimalValue> for InputValue {
    fn from(value: DecimalValue) -> Self {
        Self::Decimal(value)
    }
}

/// Ordered host inputs. Repeated insertions are retained and diagnosed by the compiler.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InputValues {
    entries: Vec<(String, InputValue)>,
}

impl InputValues {
    /// Creates an empty input set.
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Appends one host input. Supplying the same name twice is a compile-time error.
    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<InputValue>) -> &mut Self {
        self.entries.push((name.into(), value.into()));
        self
    }

    /// Parses a JSON object into exact recursive values while retaining repeated keys.
    pub fn from_json_str(source: &str) -> Result<Self, InputJsonError> {
        if !source.trim_start().starts_with('{') {
            serde_json::from_str::<Box<RawValue>>(source).map_err(InputJsonError::Json)?;
            return Err(InputJsonError::NotObject);
        }
        let object = parse_raw_object(source)?;
        let mut inputs = Self::new();
        for (name, raw) in object {
            let value = parse_input_json(raw.get(), &name)?;
            inputs.insert(name, value);
        }
        Ok(inputs)
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (&str, &InputValue)> {
        self.entries
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }
}
struct RawObjectVisitor;

impl<'de> Visitor<'de> for RawObjectVisitor {
    type Value = Vec<(String, Box<RawValue>)>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entries = Vec::new();
        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }
        Ok(entries)
    }
}

struct RawArrayVisitor;

impl<'de> Visitor<'de> for RawArrayVisitor {
    type Value = Vec<Box<RawValue>>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON array")
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element()? {
            values.push(value);
        }
        Ok(values)
    }
}

fn parse_raw_object(source: &str) -> Result<Vec<(String, Box<RawValue>)>, InputJsonError> {
    let mut deserializer = serde_json::Deserializer::from_str(source);
    let object = deserializer
        .deserialize_map(RawObjectVisitor)
        .map_err(InputJsonError::Json)?;
    deserializer.end().map_err(InputJsonError::Json)?;
    Ok(object)
}

fn parse_raw_array(source: &str) -> Result<Vec<Box<RawValue>>, InputJsonError> {
    let mut deserializer = serde_json::Deserializer::from_str(source);
    let values = deserializer
        .deserialize_seq(RawArrayVisitor)
        .map_err(InputJsonError::Json)?;
    deserializer.end().map_err(InputJsonError::Json)?;
    Ok(values)
}

fn parse_input_json(source: &str, path: &str) -> Result<InputValue, InputJsonError> {
    let source = source.trim();
    match source.as_bytes().first().copied() {
        Some(b'"') => serde_json::from_str(source)
            .map(InputValue::String)
            .map_err(InputJsonError::Json),
        Some(b't' | b'f') => serde_json::from_str(source)
            .map(InputValue::Bool)
            .map_err(InputJsonError::Json),
        Some(b'[') => parse_raw_array(source)?
            .into_iter()
            .enumerate()
            .map(|(index, raw)| parse_input_json(raw.get(), &format!("{path}[{index}]")))
            .collect::<Result<Vec<_>, _>>()
            .map(InputValue::List),
        Some(b'{') => parse_raw_object(source)?
            .into_iter()
            .map(|(name, raw)| {
                let field_path = format!("{path}.{name}");
                parse_input_json(raw.get(), &field_path).map(|value| (name, value))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(InputValue::Record),
        Some(b'n') => {
            serde_json::from_str::<()>(source).map_err(InputJsonError::Json)?;
            Ok(InputValue::Option(None))
        }
        Some(_) => {
            serde_json::from_str::<serde_json::Number>(source).map_err(InputJsonError::Json)?;
            if source.contains(['.', 'e', 'E']) {
                source.parse().map(InputValue::Decimal).map_err(|_| {
                    InputJsonError::NumberOutOfRange {
                        name: path.to_owned(),
                    }
                })
            } else {
                source
                    .parse()
                    .map(InputValue::Int)
                    .map_err(|_| InputJsonError::NumberOutOfRange {
                        name: path.to_owned(),
                    })
            }
        }
        None => Err(InputJsonError::Json(
            serde_json::from_str::<serde_json::Value>(source).expect_err("empty JSON is invalid"),
        )),
    }
}

/// JSON input-file error reported before DSL compilation.
#[derive(Debug)]
pub enum InputJsonError {
    /// Invalid JSON syntax.
    Json(serde_json::Error),
    /// The JSON root was not an object.
    NotObject,
    /// A JSON number did not fit the exact runtime types.
    NumberOutOfRange { name: String },
}

impl fmt::Display for InputJsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid JSON: {error}"),
            Self::NotObject => formatter.write_str("parameter JSON root must be an object"),
            Self::NumberOutOfRange { name } => {
                write!(
                    formatter,
                    "parameter `{name}` is outside the exact numeric range"
                )
            }
        }
    }
}

impl Error for InputJsonError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::NotObject | Self::NumberOutOfRange { .. } => None,
        }
    }
}
