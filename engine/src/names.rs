//! Text shared by the Telegram and Discord messages.

/// `Example` from `https://www.example.com/...`; an IP address or `localhost` is shown as is.
pub fn domain_name(url: &str) -> String {
    let rest = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once(':').filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit())).map_or(host, |(h, _)| h);
    if host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return host.to_string();
    }
    capitalize(host.split('.').next().unwrap_or(""))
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
        assert_eq!(domain_name("https://www.example.com/x"), "Example");
        assert_eq!(domain_name("http://127.0.0.1:9997/"), "127.0.0.1");
        assert_eq!(domain_name("https://sub.site.org:8443/a?b=1"), "Sub");
    }

    #[test]
    fn captions() {
        assert!(caption(&["+1 234-5".into()]).contains("`+12345`"));
        assert!(caption(&["1".into(), "2".into()]).contains("Found `2` numbers"));
    }
}
