use super::*;

impl SurfaceDesugar<'_> {
    pub(super) fn split_absolute_length(raw: &str) -> Option<(&str, LengthUnit)> {
        if let Some(number) = raw.strip_suffix("pt") {
            Some((number, LengthUnit::Points))
        } else if let Some(number) = raw.strip_suffix("mm") {
            Some((number, LengthUnit::Millimeters))
        } else if let Some(number) = raw.strip_suffix("cm") {
            Some((number, LengthUnit::Centimeters))
        } else {
            raw.strip_suffix("in")
                .map(|number| (number, LengthUnit::Inches))
        }
    }
    pub(super) fn parse_unsigned_decimal(raw: &str) -> Option<(u128, u128)> {
        let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
        let denominator = 10_u128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        let whole = whole.parse::<u128>().ok()?;
        let fraction = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<u128>().ok()?
        };
        let numerator = whole.checked_mul(denominator)?.checked_add(fraction)?;
        Some((numerator, denominator))
    }
    pub(super) fn parse_positive_decimal(raw: &str) -> Option<(u128, u128)> {
        let (numerator, denominator) = Self::parse_unsigned_decimal(raw)?;
        (numerator > 0).then_some((numerator, denominator))
    }
    pub(super) fn parse_nonnegative_decimal(raw: &str) -> Option<(u128, u128)> {
        let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
        let denominator = 10_u128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        let whole = whole.parse::<u128>().ok()?;
        let fraction = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<u128>().ok()?
        };
        let numerator = whole.checked_mul(denominator)?.checked_add(fraction)?;
        Some((numerator, denominator))
    }
    pub(super) fn length_to_nonnegative_twips(
        numerator: u128,
        denominator: u128,
        unit: LengthUnit,
    ) -> Option<u32> {
        let (factor_numerator, factor_denominator) = match unit {
            LengthUnit::Points => (20_u128, 1_u128),
            LengthUnit::Millimeters => (7_200, 127),
            LengthUnit::Centimeters => (72_000, 127),
            LengthUnit::Inches => (1_440, 1),
        };
        let rounded =
            Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)?;
        u32::try_from(rounded).ok()
    }
    pub(super) fn length_to_twips(
        numerator: u128,
        denominator: u128,
        unit: LengthUnit,
    ) -> Option<u32> {
        let (factor_numerator, factor_denominator) = match unit {
            LengthUnit::Points => (20_u128, 1_u128),
            LengthUnit::Millimeters => (7_200, 127),
            LengthUnit::Centimeters => (72_000, 127),
            LengthUnit::Inches => (1_440, 1),
        };
        let rounded =
            Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)?;
        let rounded = u32::try_from(rounded).ok()?;
        (rounded > 0).then_some(rounded)
    }
    pub(super) fn length_to_emu(
        numerator: u128,
        denominator: u128,
        unit: LengthUnit,
    ) -> Option<i64> {
        const MAX_POSITIVE_COORDINATE: u128 = 27_273_042_316_900;
        let factor = match unit {
            LengthUnit::Points => 12_700_u128,
            LengthUnit::Millimeters => 36_000,
            LengthUnit::Centimeters => 360_000,
            LengthUnit::Inches => 914_400,
        };
        let rounded = Self::round_scaled(numerator, denominator, factor, 1)?;
        (rounded > 0 && rounded <= MAX_POSITIVE_COORDINATE)
            .then(|| i64::try_from(rounded).ok())
            .flatten()
    }
    pub(super) fn round_scaled(
        numerator: u128,
        denominator: u128,
        factor_numerator: u128,
        factor_denominator: u128,
    ) -> Option<u128> {
        let scaled_numerator = numerator.checked_mul(factor_numerator)?;
        let scaled_denominator = denominator.checked_mul(factor_denominator)?;
        let whole = scaled_numerator / scaled_denominator;
        let remainder = scaled_numerator % scaled_denominator;
        whole.checked_add((remainder >= scaled_denominator / 2 + scaled_denominator % 2) as u128)
    }
}
