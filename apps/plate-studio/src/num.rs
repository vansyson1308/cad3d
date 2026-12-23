//! Numbers as Vietnamese readers write them, for messages and drawings. Comparisons never use
//! these texts: they are made on the numbers before any rounding.

fn comma(s: String) -> String {
    s.replace('.', ",").replace('-', "−")
}

fn trimmed(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" { "0".into() } else { s.into() }
}

/// A dimension: up to six decimals, none that are only zeros. `62,5`.
pub fn dim(v: f64) -> String {
    comma(trimmed(v, 6))
}

/// A dimension with a decimal point, for files other programs read.
pub fn point(v: f64) -> String {
    trimmed(v, 9)
}

/// A measured distance: two decimals, and more while it would read the same as `limit` though the
/// two differ by more than `slack`. `1,60`; `2,9999` beside a limit of 3.
pub fn beside(v: f64, limit: f64, slack: f64) -> String {
    for places in 2..10 {
        let (a, b) = (format!("{v:.places$}"), format!("{limit:.places$}"));
        if a != b || (v - limit).abs() <= slack {
            return comma(a);
        }
    }
    comma(format!("{v:.10}"))
}

/// A distance with no limit to compare: two decimals, and none for a whole number.
pub fn length(v: f64) -> String {
    if (v - v.round()).abs() < 5e-10 {
        comma(trimmed(v, 0))
    } else if v.abs() < 0.005 {
        comma(trimmed(v, 6))
    } else {
        comma(format!("{v:.2}"))
    }
}

/// Small counts in words, to start a sentence with: `Bốn`.
pub fn count(n: usize) -> String {
    const WORDS: [&str; 9] = [
        "Không", "Một", "Hai", "Ba", "Bốn", "Năm", "Sáu", "Bảy", "Tám",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |w| (*w).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_appear_only_when_they_tell_something() {
        assert_eq!(dim(120.0), "120");
        assert_eq!(dim(62.5), "62,5");
        assert_eq!(dim(-0.0), "0");
        assert_eq!(dim(-3.25), "−3,25");
        assert_eq!(point(-3.25), "-3.25");
        assert_eq!(length(3.0), "3");
        assert_eq!(length(52.522), "52,52");
        assert_eq!(count(4), "Bốn");
        assert_eq!(count(12), "12");
    }

    #[test]
    fn a_value_near_its_limit_never_reads_as_the_limit() {
        assert_eq!(beside(74f64.sqrt() - 7.0, 3.0, 1e-9), "1,60");
        assert_eq!(beside(2.9999, 3.0, 1e-9), "2,9999");
        assert_eq!(beside(3.0001, 3.0, 1e-9), "3,0001");
        assert_eq!(beside(2.999_999, 3.0, 1e-9), "2,999999");
        assert_eq!(beside(3.0, 3.0, 1e-9), "3,00");
    }
}
