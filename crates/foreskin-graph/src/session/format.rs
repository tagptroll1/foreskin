//! Numbers as nodes show them (`GraphicsStuff.DoubleToString`,
//! `GraphElement.BuildingQuantityToText`), rounded as .NET formats them: half away from zero on
//! the decimal digits.

/// The decimal digits of `value` (at most 15 significant, as .NET takes them) rounded to
/// `decimals` places, without the sign.
fn fixed(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return value.abs().to_string();
    }
    let scientific = format!("{:.14e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|d| d - b'0').collect();

    // Digits to keep: those before the point and `decimals` after it.
    let keep = exponent + 1 + decimals as i64;
    if keep < 0 {
        digits.clear();
    } else {
        let keep = keep as usize;
        let round_up = digits.get(keep).is_some_and(|&d| d >= 5);
        digits.resize(keep, 0);
        if round_up {
            let mut carry = true;
            for digit in digits.iter_mut().rev() {
                *digit = (*digit + 1) % 10;
                carry = *digit == 0;
                if !carry {
                    break;
                }
            }
            if carry {
                digits.insert(0, 1);
            }
        }
    }
    while digits.len() < decimals + 1 {
        digits.insert(0, 0);
    }
    let mut text: String = digits.iter().map(|&d| char::from(b'0' + d)).collect();
    if decimals > 0 {
        text.insert(text.len() - decimals, '.');
    }
    text
}

fn trim_zeros(mut text: String) -> String {
    if text.contains('.') {
        let length = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(length);
    }
    text
}

fn signed(value: f64, text: String) -> String {
    if value < 0.0 && text.bytes().any(|c| (b'1'..=b'9').contains(&c)) {
        format!("-{text}")
    } else {
        text
    }
}

/// .NET `"0.##"` and friends: up to `decimals` places.
pub(super) fn optional_decimals(value: f64, decimals: usize) -> String {
    signed(value, trim_zeros(fixed(value, decimals)))
}

/// .NET `"0.00e0"` (`trim` false) and `"0.##e0"` (`trim` true).
fn exponential(value: f64, trim: bool) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    let mut exponent: i32 = if value == 0.0 {
        0
    } else {
        value.abs().log10().floor() as i32
    };
    let mut mantissa = fixed(value.abs() / 10_f64.powi(exponent), 2);
    if mantissa.starts_with("10") {
        exponent += 1;
        mantissa = fixed(value.abs() / 10_f64.powi(exponent), 2);
    }
    if trim {
        mantissa = trim_zeros(mantissa);
    }
    signed(value, format!("{mantissa}e{exponent}"))
}

/// A signed whole percentage, .NET `"{0:+0%; -0%; 0%}"`.
pub(super) fn signed_percent(value: f64) -> String {
    let digits = fixed(value * 100.0, 0);
    if digits == "0" {
        " 0%".to_string()
    } else if value > 0.0 {
        format!("+{digits}%")
    } else {
        format!(" -{digits}%")
    }
}

pub fn double_to_string(value: f64) -> String {
    let size = value.abs();
    if size >= 100_000.0 {
        exponential(value, false)
    } else if size >= 10_000.0 {
        optional_decimals(value, 0)
    } else if size >= 100.0 {
        optional_decimals(value, 1)
    } else if size >= 10.0 {
        optional_decimals(value, 2)
    } else if size >= 0.1 {
        optional_decimals(value, 3)
    } else if size != 0.0 {
        optional_decimals(value, 6)
    } else {
        "0".to_string()
    }
}

/// `GraphicsStuff.DoubleToEnergy`: `1.5 KW`, `20 W`.
pub fn double_to_energy(value: f64, unit: &str) -> String {
    let size = value.abs();
    let (scaled, prefix) = if size >= 1e12 {
        (value / 1e12, "P")
    } else if size >= 1e9 {
        (value / 1e9, "G")
    } else if size >= 1e6 {
        (value / 1e6, "M")
    } else if size >= 1e3 {
        (value / 1e3, "K")
    } else {
        (value, "")
    };
    format!("{} {prefix}{unit}", optional_decimals(scaled, 2))
}

/// A whole number of buildings as the summary lists show it: .NET `"N0"`, or `"0.##e0"` from ten
/// million on. The thousands separator is a comma (C# follows the current culture).
pub fn building_count_text(count: i64) -> String {
    if count >= 10_000_000 {
        return exponential(count as f64, true);
    }
    let digits = count.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if count < 0 {
        return format!("-{grouped}");
    }
    grouped
}

/// `round_up`: the "round assembler count" setting.
pub fn building_quantity_to_text(quantity: f64, round_up: bool) -> String {
    if quantity >= 10_000.0 {
        exponential(quantity, true)
    } else if round_up {
        optional_decimals(quantity.ceil(), 0)
    } else if quantity >= 0.1 {
        optional_decimals(quantity, 1)
    } else if quantity != 0.0 {
        "<0.1".to_string()
    } else {
        "0".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_are_rounded_as_dotnet_does() {
        for (value, text) in [
            (0.0, "0"),
            (10.0, "10"),
            (0.125, "0.125"),
            (12.345, "12.35"),
            (123.45, "123.5"),
            (9.9999, "10"),
            (0.05, "0.05"),
            (0.000_000_4, "0"),
            (-2.5, "-2.5"),
            (12_345.6, "12346"),
            (123_456.0, "1.23e5"),
            (999_999.0, "1.00e6"),
        ] {
            assert_eq!(double_to_string(value), text, "{value}");
        }
    }

    #[test]
    fn building_counts() {
        assert_eq!(building_quantity_to_text(2.25, false), "2.3");
        assert_eq!(building_quantity_to_text(2.25, true), "3");
        assert_eq!(building_quantity_to_text(0.01, false), "<0.1");
        assert_eq!(building_quantity_to_text(20_000.0, false), "2e4");
        assert_eq!(signed_percent(0.5), "+50%");
        assert_eq!(signed_percent(-0.2), " -20%");
        assert_eq!(signed_percent(0.0), " 0%");
    }

    #[test]
    fn building_count_and_percentage_edges() {
        for (quantity, text) in [
            (0.0, "0"),
            (0.099_9, "<0.1"),
            (0.1, "0.1"),
            (36.6, "36.6"),
            (2.04, "2"),
            (9_999.0, "9999"),
            (12_345.0, "1.23e4"),
        ] {
            assert_eq!(building_quantity_to_text(quantity, false), text, "{quantity}");
        }
        assert_eq!(building_quantity_to_text(0.01, true), "1");
        assert_eq!(building_quantity_to_text(0.0, true), "0");
        for (value, text) in [
            (1.0, "+100%"),
            (0.24, "+24%"),
            (5.6, "+560%"),
            (0.004, " 0%"),
            (-0.004, " 0%"),
        ] {
            assert_eq!(signed_percent(value), text, "{value}");
        }
    }
}
