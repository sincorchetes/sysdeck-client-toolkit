// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Text from the compositor is cut before it is given on.

/// `text`, cut to `most` bytes at a character, never in the middle of one.
pub(crate) fn cut(mut text: String, most: usize) -> String {
    if text.len() > most {
        let mut end = most;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_text_is_kept_whole() {
        assert_eq!(cut("web".into(), 10), "web");
        assert_eq!(cut("abc".into(), 3), "abc");
        assert_eq!(cut(String::new(), 0), "");
    }

    #[test]
    fn a_long_text_is_cut_to_the_limit() {
        assert_eq!(cut("abcdef".into(), 4), "abcd");
    }

    #[test]
    fn a_text_is_never_cut_in_the_middle_of_a_character() {
        // `é` takes two bytes: a cut at 2 would split it.
        assert_eq!(cut("aé".into(), 2), "a");
        assert_eq!(cut("éé".into(), 3), "é");
        assert_eq!(cut("é".into(), 1), "");
    }
}
