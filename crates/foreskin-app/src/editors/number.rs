//! Number formats of the editors.

/// The decimals an input shows for `value` (`MathDecimals.GetDecimals`), at most `max`.
pub fn decimals(value: f64, max: usize) -> usize {
    (0..max)
        .find(|&places| {
            let scaled = value * 10f64.powi(places as i32);
            // The C# inputs hold decimals, which drop the binary noise.
            (scaled - scaled.round()).abs() <= 1e-9 * scaled.abs().max(1.0)
        })
        .unwrap_or(max)
}

/// The C# formats "0.#", "0.##" and "0.####".
pub fn trimmed(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// The C# format "P0".
pub fn percent(value: f64) -> String {
    format!("{:.0}%", value * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(decimals(3.0, 4), 0);
        assert_eq!(decimals(0.1, 4), 1);
        assert_eq!(decimals(1.25, 4), 2);
        assert_eq!(decimals(1.0 / 3.0, 4), 4);
        assert_eq!(trimmed(1.50, 2), "1.5");
        assert_eq!(trimmed(20.0, 4), "20");
        assert_eq!(percent(-0.8), "-80%");
    }
}
