/// Number of complete lines to send together to the translation provider.
///
/// The byte target is soft for a single long paragraph. Never split an individual
/// paragraph in the middle of a word or a UTF-8 scalar. The caller caps the
/// overall IPC input to 12,000 characters.
pub(super) fn line_count(lines: &[&str], target: usize) -> usize {
    let Some((first, rest)) = lines.split_first() else { return 0 };
    let mut bytes = first.len();
    let mut count = 1;
    for next in rest {
        let new_bytes = bytes.saturating_add(1).saturating_add(next.len());
        if new_bytes > target {
            break;
        }
        bytes = new_bytes;
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::line_count;

    fn pack<'a>(lines: &'a [&'a str], target: usize) -> Vec<String> {
        let mut left = lines;
        let mut chunks = Vec::new();
        while !left.is_empty() {
            let count = line_count(left, target);
            assert!(count > 0 && count <= left.len());
            let (head, tail) = left.split_at(count);
            chunks.push(head.join("\n"));
            left = tail;
        }
        chunks
    }

    #[test]
    fn empty_slice_and_empty_lines_have_different_meanings() {
        assert_eq!(line_count(&[], 1400), 0);
        assert_eq!(line_count(&[""], 1400), 1);
        assert_eq!(pack(&["", "", "hi", "", ""], 2).join("\n"), "\n\nhi\n\n");
    }

    #[test]
    fn exact_or_oversize_paragraph_is_consumed_in_one_piece() {
        for n in [1399, 1400, 1401, 12_000] {
            let paragraph = "x".repeat(n);
            let lines = [paragraph.as_str(), "next"];
            assert_eq!(pack(&lines, 1400), vec![paragraph.as_str(), "next"]);
        }
    }

    #[test]
    fn newline_bytes_count_and_exact_fits_are_accepted() {
        assert_eq!(pack(&["ab", "cd", "e"], 5), vec!["ab\ncd", "e"]);
        assert_eq!(pack(&["ab", "cd"], 4), vec!["ab", "cd"]);
    }

    #[test]
    fn unicode_scalars_and_blank_line_topology_are_preserved() {
        let vietnamese = "Hướng dẫn ".repeat(180);
        let lines = ["", "簡介", "", vietnamese.as_str(), "", "", "Kết", ""];
        for budget in [0, 1, 6, 14, 1400, 20_000] {
            let chunks = pack(&lines, budget);
            assert_eq!(chunks.join("\n"), lines.join("\n"));
        }
    }
}
