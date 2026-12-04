//! Markdown (chapter 4). M1 provides the rule check needed for the line count (V5); the inline
//! parser follows in milestone M4.

/// Whether a line is a horizontal rule: at least 3 equal characters `-`, `*` or `_`, spaces
/// ignored (FA-MD-04).
pub fn is_rule(line: &str) -> bool {
    let mut marker = None;
    let mut count = 0usize;
    for c in line.chars().filter(|&c| c != ' ') {
        if !matches!(c, '-' | '*' | '_') || marker.is_some_and(|m| m != c) {
            return false;
        }
        marker = Some(c);
        count += 1;
    }
    count >= 3
}

#[cfg(test)]
mod tests {
    use super::is_rule;

    #[test]
    fn fa_md_04_rules() {
        for rule in ["---", "***", "___", "- - -", " ----- ", "*  *  *"] {
            assert!(is_rule(rule), "{rule:?}");
        }
        for text in ["--", "-*-", "--- x", "", "   ", "===", "-\t--"] {
            assert!(!is_rule(text), "{text:?}");
        }
    }
}
