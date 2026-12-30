use crate::error::{AppError, AppResult};
use rust_decimal::{Decimal, RoundingStrategy};
use std::str::FromStr;

pub const CURRENCY_SCALE: u32 = 2;
pub const QUANTITY_SCALE: u32 = 4;

/// Membersihkan input angka format Indonesia/internasional (misal "Rp 62.000,50", "3,4", "62.000").
pub fn sanitize_input_number(raw: &str) -> String {
    let mut trimmed = raw.trim().to_string();
    if trimmed.len() >= 2 && trimmed[..2].eq_ignore_ascii_case("rp") {
        trimmed = trimmed[2..]
            .trim_start_matches('.')
            .trim_start()
            .to_string();
    }
    trimmed = trimmed.replace(' ', "");
    if trimmed.is_empty() {
        return String::new();
    }

    let has_dot = trimmed.contains('.');
    let has_comma = trimmed.contains(',');

    if has_dot && has_comma {
        return trimmed.replace('.', "").replace(',', ".");
    }

    if has_dot && is_indonesian_thousand_pattern(&trimmed) {
        return trimmed.replace('.', "");
    }

    trimmed.replace(',', ".")
}

fn is_indonesian_thousand_pattern(s: &str) -> bool {
    let unsigned = s.strip_prefix('-').unwrap_or(s);
    let mut parts = unsigned.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let rest: Vec<&str> = parts.collect();
    !rest.is_empty()
        && rest
            .iter()
            .all(|part| part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
}

pub fn parse_decimal(raw: &str, field_name: &str) -> AppResult<Decimal> {
    let sanitized = sanitize_input_number(raw);
    if sanitized.is_empty() {
        return Err(AppError::Validation(format!(
            "{field_name} harus berupa angka yang valid"
        )));
    }
    Decimal::from_str(&sanitized)
        .map_err(|_| AppError::Validation(format!("{field_name} harus berupa angka yang valid")))
}

pub fn round_currency(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(CURRENCY_SCALE, RoundingStrategy::MidpointAwayFromZero)
}

pub fn round_quantity(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(QUANTITY_SCALE, RoundingStrategy::MidpointAwayFromZero)
}

pub fn format_currency_db(value: Decimal) -> String {
    format!("{:.2}", round_currency(value))
}

pub fn format_quantity_db(value: Decimal) -> String {
    format!("{:.4}", round_quantity(value))
}

pub fn percentage_of(percentage: Decimal, base_amount: Decimal) -> Decimal {
    let hundred = Decimal::from(100);
    round_currency((percentage * base_amount) / hundred)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn test_sanitize_indonesian_formats() {
        assert_eq!(sanitize_input_number("Rp 62.000"), "62000");
        assert_eq!(sanitize_input_number("Rp. 200.000"), "200000");
        assert_eq!(sanitize_input_number("62.000,50"), "62000.50");
        assert_eq!(sanitize_input_number("3,4"), "3.4");
        assert_eq!(sanitize_input_number("1.250.000"), "1250000");
        assert_eq!(sanitize_input_number("2.5"), "2.5");
    }

    #[test]
    fn test_rounding_midpoint_away_from_zero() {
        assert_eq!(round_currency(dec!(10.005)), dec!(10.01));
        assert_eq!(round_quantity(dec!(1.23455)), dec!(1.2346));
    }
}
