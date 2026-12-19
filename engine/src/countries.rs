//! Country-code detection from a phone number.
const CODES: &[(&str, &str)] = &[
    ("1", "us"), ("7", "ru"), ("30", "gr"), ("31", "nl"), ("32", "be"), ("33", "fr"),
    ("34", "es"), ("39", "it"), ("40", "ro"), ("41", "ch"), ("43", "at"), ("44", "gb"),
    ("45", "dk"), ("46", "se"), ("48", "pl"), ("49", "de"), ("52", "mx"), ("55", "br"),
    ("60", "my"), ("61", "au"), ("62", "id"), ("63", "ph"), ("65", "sg"), ("66", "th"),
    ("77", "kz"), ("81", "jp"), ("82", "kr"), ("84", "vn"), ("86", "cn"), ("91", "in"),
    ("212", "ma"), ("225", "ci"), ("230", "mu"), ("234", "ng"), ("351", "pt"), ("353", "ie"),
    ("354", "is"), ("358", "fi"), ("359", "bg"), ("370", "lt"), ("371", "lv"), ("372", "ee"),
    ("380", "ua"), ("381", "rs"), ("385", "hr"), ("386", "si"), ("387", "ba"), ("420", "cz"),
    ("421", "sk"), ("670", "tl"), ("852", "hk"), ("886", "tw"), ("972", "il"), ("995", "ge"),
    ("1787", "pr"), ("1939", "pr"),
];

/// Strip spaces, dashes and '+'.
pub fn clean_number(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '+').collect()
}

/// Longest matching (country code, ISO code) for a cleaned number.
fn detect(n: &str) -> Option<(&'static str, &'static str)> {
    CODES.iter().filter(|(c, _)| n.starts_with(c)).max_by_key(|(c, _)| c.len()).copied()
}

/// Flag URL for the country the number belongs to.
pub fn flag_url(number: &str) -> Option<String> {
    detect(&clean_number(number)).map(|(_, iso)| format!("https://flagpedia.net/data/flags/w580/{iso}.png"))
}

/// `+44 7911123456`; with `strip_code` just `7911123456`. Unknown countries keep the whole number.
pub fn format_number(number: &str, strip_code: bool) -> String {
    let n = clean_number(number);
    match detect(&n) {
        Some((code, _)) if strip_code => n[code.len()..].to_string(),
        Some((code, _)) => format!("+{code} {}", &n[code.len()..]),
        None if strip_code => n,
        None => format!("+{n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_number("+44 7911-123456", false), "+44 7911123456");
        assert_eq!(format_number("447911123456", true), "7911123456");
        assert_eq!(format_number("17875551234", false), "+1787 5551234");
        assert_eq!(format_number("19395551234", false), "+1939 5551234");
        assert_eq!(format_number("999123", false), "+999123");
    }

    #[test]
    fn flags() {
        assert!(flag_url("+1 939-382-9008").unwrap().ends_with("/pr.png"));
        assert!(flag_url("+1 573-847-7131").unwrap().ends_with("/us.png"));
        assert!(flag_url("+34 612 345 678").unwrap().ends_with("/es.png"));
        assert_eq!(flag_url("+999 1"), None);
    }
}
