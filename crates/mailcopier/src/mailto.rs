pub fn parse_email(arg: &str) -> String {
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let without_scheme = if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("mailto:") {
        &trimmed[7..]
    } else {
        trimmed
    };

    let before_query = match without_scheme.find('?') {
        Some(idx) => &without_scheme[..idx],
        None => without_scheme,
    };

    percent_decode(before_query).trim().to_owned()
}

pub fn short_email(email: &str) -> String {
    if email.is_empty() {
        return String::new();
    }

    let char_count = email.chars().count();
    if char_count > 40 {
        let prefix: String = email.chars().take(37).collect();
        format!("{prefix}...")
    } else {
        email.to_owned()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_mailto() {
        assert_eq!(parse_email("mailto:hola@ejemplo.com"), "hola@ejemplo.com");
    }

    #[test]
    fn parses_uppercase_scheme_and_query() {
        assert_eq!(
            parse_email("MAILTO:user%2Btag%40domain.com?subject=Hola&body=Test"),
            "user+tag@domain.com"
        );
    }

    #[test]
    fn handles_utf8_percent_encoding() {
        assert_eq!(parse_email("mailto:pe%C3%B1a@test.es"), "peña@test.es");
    }

    #[test]
    fn handles_empty_and_whitespace() {
        assert_eq!(parse_email("   "), "");
        assert_eq!(parse_email("mailto:"), "");
    }

    #[test]
    fn truncates_long_emails_utf8_safely() {
        let long = "usuario.muy.largo.con.muchos.caracteres@subdominio.ejemplo.com";
        let short = short_email(long);
        assert_eq!(short.chars().count(), 40);
        assert!(short.ends_with("..."));
    }
}
