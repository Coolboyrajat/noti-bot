//! Text shared by the Telegram and Discord messages.

/// `Esimplus` from `https://www.esimplus.me/...`.
pub fn domain_name(url: &str) -> String {
    let host = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    capitalize(host.split('/').next().unwrap_or("").split('.').next().unwrap_or(""))
}

pub fn capitalize(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &ch.as_str().to_lowercase(),
        None => String::new(),
    }
}

/// Headline + number(s), Markdown (Telegram and Discord both render it).
pub fn caption(numbers: &[String]) -> String {
    match numbers {
        [one] => format!("🎁 *New Number Added* 🎁\n\n`{}` check it out! 💖", one.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>()),
        _ => format!("🎁 *New Numbers Added* 🎁\n\nFound `{}` numbers, check them out! 💖", numbers.len()),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(domain_name("https://www.esimplus.me/x"), "Esimplus");
    }

    #[test]
    fn captions() {
        assert!(caption(&["+1 234-5".into()]).contains("`+12345`"));
        assert!(caption(&["1".into(), "2".into()]).contains("Found `2` numbers"));
    }
}
