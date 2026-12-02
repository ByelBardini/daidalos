//! Números no formato pt-BR: milhar com ponto, decimal com vírgula e o sinal de
//! menos tipográfico (U+2212), como nas telas aprovadas.

const THOUSANDS_SEPARATOR: char = '.';
const DECIMAL_SEPARATOR: char = ',';
const MINUS_SIGN: char = '\u{2212}';

/// Formata `value` em pt-BR com exatamente `fraction_digits` casas decimais,
/// arredondando a metade para longe do zero.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::number::format_number;
///
/// assert_eq!(format_number(1680.0, 0), "1.680");
/// assert_eq!(format_number(0.02, 2), "0,02");
/// assert_eq!(format_number(-4.0, 0), "\u{2212}4");
/// ```
#[must_use]
pub fn format_number(value: f64, fraction_digits: u8) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    let digits = scaled_digits(value.abs(), fraction_digits);
    let (integer, fraction) = split_fraction(&digits, usize::from(fraction_digits));
    let mut formatted = String::new();
    if value.is_sign_negative() && digits.bytes().any(|digit| digit != b'0') {
        formatted.push(MINUS_SIGN);
    }
    formatted.push_str(&group_thousands(&integer));
    if !fraction.is_empty() {
        formatted.push(DECIMAL_SEPARATOR);
        formatted.push_str(&fraction);
    }
    formatted
}

/// Quantas casas decimais `value` precisa para não perder nada, até `limit`.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::number::natural_fraction_digits;
///
/// assert_eq!(natural_fraction_digits(17.25, 6), 2);
/// assert_eq!(natural_fraction_digits(140.0, 6), 0);
/// ```
#[must_use]
pub fn natural_fraction_digits(value: f64, limit: u8) -> u8 {
    let shortest = value.abs().to_string();
    let Some((_, fraction)) = shortest.split_once('.') else {
        return 0;
    };
    u8::try_from(fraction.len()).map_or(limit, |digits| digits.min(limit))
}

/// Os dígitos de `value × 10^fraction_digits` arredondado, sem separador.
fn scaled_digits(value: f64, fraction_digits: u8) -> String {
    // `f64::round` arredonda a metade para longe do zero: 17,25 → 17,3, como no rodapé.
    let scaled = (value * 10_f64.powi(i32::from(fraction_digits))).round();
    format!("{scaled:.0}")
}

/// Separa os dígitos em parte inteira e as últimas `fraction_len` casas,
/// completando com zeros à esquerda (`"2"` com 2 casas → `("0", "02")`).
fn split_fraction(digits: &str, fraction_len: usize) -> (String, String) {
    let mut padded = format!("{digits:0>width$}", width = fraction_len + 1);
    let fraction = padded.split_off(padded.len() - fraction_len);
    (padded, fraction)
}

/// Põe o ponto de milhar a cada três dígitos, da direita para a esquerda.
fn group_thousands(integer: &str) -> String {
    let mut grouped = String::with_capacity(integer.len() + integer.len() / 3);
    for (index, digit) in integer.chars().enumerate() {
        let remaining = integer.len() - index;
        if index > 0 && remaining.is_multiple_of(3) {
            grouped.push(THOUSANDS_SEPARATOR);
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fraction_uses_comma_and_keeps_leading_zeros() {
        assert_eq!(format_number(0.02, 2), "0,02");
    }

    #[test]
    fn thousands_use_a_dot() {
        assert_eq!(format_number(1680.0, 0), "1.680");
        assert_eq!(format_number(1_234_567.0, 0), "1.234.567");
        assert_eq!(format_number(999.0, 0), "999");
    }

    #[test]
    fn negative_uses_typographic_minus() {
        assert_eq!(format_number(-4.0, 0), "\u{2212}4");
        assert_eq!(format_number(-1680.5, 1), "\u{2212}1.680,5");
    }

    #[test]
    fn half_rounds_away_from_zero() {
        assert_eq!(format_number(17.25, 1), "17,3");
        assert_eq!(format_number(-17.25, 1), "\u{2212}17,3");
    }

    #[test]
    fn value_that_rounds_to_zero_has_no_sign() {
        assert_eq!(format_number(-0.001, 2), "0,00");
        assert_eq!(format_number(-0.0, 0), "0");
    }

    #[test]
    fn non_finite_value_is_written_as_is() {
        assert_eq!(format_number(f64::NAN, 2), "NaN");
        assert_eq!(format_number(f64::INFINITY, 0), "inf");
    }

    #[test]
    fn natural_digits_follow_the_shortest_representation() {
        assert_eq!(natural_fraction_digits(0.02, 6), 2);
        assert_eq!(natural_fraction_digits(-4.0, 6), 0);
        assert_eq!(natural_fraction_digits(0.123_456_789, 3), 3);
    }
}
