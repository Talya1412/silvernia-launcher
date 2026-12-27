/// Returns the longest complete UTF-8 prefix within the diagnostic byte budget.
pub(super) fn bounded(text: &str, max_bytes: usize) -> &str {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::bounded;

    #[test]
    fn ascii_preview_respects_the_byte_limit() {
        assert_eq!(bounded("Silvernia", 6), "Silver");
    }

    #[test]
    fn multilingual_previews_contain_only_complete_characters() {
        let text = "A\u{1edf}B";
        assert_eq!(bounded(text, 0), "");
        assert_eq!(bounded(text, 3), "A");
        assert_eq!(bounded(text, 4), "A\u{1edf}");
        assert_eq!(bounded(text, usize::MAX), text);
    }
}
