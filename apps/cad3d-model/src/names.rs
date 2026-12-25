//! What people call things, made fit for a line of text and for the name of a file.

/// `text` without the characters a one-line name cannot hold, its ends trimmed.
pub fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A letter without its Vietnamese marks.
fn plain_letter(c: char) -> Option<char> {
    const GROUPS: [(char, &str); 7] = [
        ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
        ('e', "èéẻẽẹêềếểễệ"),
        ('i', "ìíỉĩị"),
        ('o', "òóỏõọôồốổỗộơờớởỡợ"),
        ('u', "ùúủũụưừứửữự"),
        ('y', "ỳýỷỹỵ"),
        ('d', "đ"),
    ];
    if c.is_ascii_alphanumeric() {
        return Some(c);
    }
    let low = c.to_lowercase().next()?;
    let (to, _) = GROUPS.iter().find(|(_, g)| g.contains(low))?;
    Some(if c.is_uppercase() {
        to.to_ascii_uppercase()
    } else {
        *to
    })
}

/// `name` as a part of a file name any system takes: letters, digits and single dashes.
pub fn file_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match plain_letter(c) {
            Some(c) => out.push(c),
            // Marks written as characters of their own.
            None if ('\u{300}'..='\u{36f}').contains(&c) => {}
            None if !out.is_empty() && !out.ends_with('-') => out.push('-'),
            None => {}
        }
        if out.len() >= 48 {
            break;
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        "du-an".into()
    } else {
        out.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_hold_no_marks_no_paths_and_no_devices() {
        assert_eq!(file_stem("Đổi cụm gá • 01"), "Doi-cum-ga-01");
        assert_eq!(file_stem("../../etc/passwd"), "etc-passwd");
        assert_eq!(file_stem("C:\\Dự án\\Mới?*"), "C-Du-an-Moi");
        assert_eq!(file_stem("ga\u{301} ma\u{301}y"), "ga-may");
        assert_eq!(file_stem("•••"), "du-an");
        assert!(file_stem(&"ấ".repeat(500)).len() <= 48);
    }
}
