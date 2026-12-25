// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Decoding of the arguments of the `wl_keyboard` events.
//!
//! Everything here comes from the compositor, so it is untrusted: sizes are bounded before
//! anything is allocated, and malformed data is an error, never a panic.

use super::{KeyCode, RepeatInfo};
use std::{
    fs::File,
    io,
    num::NonZeroU32,
    os::{fd::OwnedFd, unix::fs::FileExt},
    sync::atomic::{AtomicBool, Ordering},
};

/// The biggest keymap that is read. The text of a keymap with many layouts is some hundreds of
/// KiB; this leaves room and still bounds what a compositor can make the client allocate.
pub(super) const MAX_KEYMAP_SIZE: usize = 4 << 20;

/// The highest repetition rate that is used, in keys per second. A higher one makes the gap
/// between two repetitions shorter than a millisecond, which keeps the event loop busy.
pub(super) const MAX_REPEAT_RATE: u32 = 1000;

/// Reads the text of the keymap that the compositor shares in `fd`.
///
/// The file is read with `pread` instead of being mapped: a mapping of a file that the compositor
/// shrinks afterwards, or of a `size` that is longer than the file, kills the client with `SIGBUS`.
/// The keymap is a NUL terminated string, so the text ends at the first NUL, if there is one. Whatever
/// comes after it (padding that a compositor leaves in the file) is not part of the keymap, and a
/// textual keymap has no NUL inside.
pub(super) fn read_keymap_text(fd: OwnedFd, size: u32) -> io::Result<String> {
    let size = size as usize;
    if size == 0 || size > MAX_KEYMAP_SIZE {
        return Err(invalid_data("the size of the keymap is zero or over the limit"));
    }

    let mut bytes = vec![0; size];
    File::from(fd).read_exact_at(&mut bytes, 0)?;
    let text_len = bytes.iter().position(|&byte| byte == 0).unwrap_or(size);
    bytes.truncate(text_len);

    if bytes.is_empty() {
        return Err(invalid_data("the keymap is empty"));
    }
    String::from_utf8(bytes).map_err(|_| invalid_data("the keymap is not valid UTF-8"))
}

/// The keycode of xkbcommon for a key of a `wl_keyboard` event, which is 8 less.
///
/// `None` if the key is so high that adding 8 overflows, which no real keyboard sends.
pub(super) fn xkb_keycode(raw: u32) -> Option<KeyCode> {
    raw.checked_add(8).map(KeyCode::new)
}

/// The repetition of a `repeat_info` event, if its values make sense.
///
/// A rate of zero disables the repetition. A negative rate or delay is not valid. A rate over
/// [`MAX_REPEAT_RATE`] is lowered to it.
pub(super) fn repeat_info(rate: i32, delay: i32) -> Option<RepeatInfo> {
    let rate = u32::try_from(rate).ok()?;
    let Some(rate) = NonZeroU32::new(rate.min(MAX_REPEAT_RATE)) else {
        return Some(RepeatInfo::Disable);
    };
    let delay = u32::try_from(delay).ok()?;
    Some(RepeatInfo::Repeat { rate, delay })
}

/// `true` the first time it is called with `first_event`, and `false` after that.
pub(super) fn is_first_event(first_event: &AtomicBool) -> bool {
    !first_event.swap(true, Ordering::AcqRel)
}

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::{
        fs::{memfd_create, MemfdFlags},
        pipe::pipe,
    };
    use std::io::Write;
    use xkbcommon::xkb;

    fn file_with(bytes: &[u8]) -> OwnedFd {
        let fd = memfd_create("keymap", MemfdFlags::CLOEXEC).unwrap();
        let mut file = File::from(fd);
        file.write_all(bytes).unwrap();
        file.into()
    }

    #[test]
    fn a_keymap_ends_at_its_nul() {
        let text = read_keymap_text(file_with(b"xkb_keymap {};\0"), 15).unwrap();

        assert_eq!(text, "xkb_keymap {};");
    }

    #[test]
    fn a_keymap_without_a_nul_is_read_whole() {
        let text = read_keymap_text(file_with(b"xkb_keymap {};"), 14).unwrap();

        assert_eq!(text, "xkb_keymap {};");
    }

    #[test]
    fn a_nul_in_the_middle_cuts_the_text_instead_of_reaching_xkbcommon() {
        let text = read_keymap_text(file_with(b"xkb_keymap\0 {};\0"), 16).unwrap();

        assert_eq!(text, "xkb_keymap");
    }

    #[test]
    fn a_keymap_of_zero_bytes_is_refused() {
        let error = read_keymap_text(file_with(b"xkb_keymap {};\0"), 0).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_keymap_that_starts_with_a_nul_is_empty_and_refused() {
        let error = read_keymap_text(file_with(b"\0\0\0"), 3).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_keymap_over_the_limit_is_refused_before_it_is_allocated() {
        let error = read_keymap_text(file_with(b""), (MAX_KEYMAP_SIZE + 1) as u32).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_keymap_of_the_longest_size_is_read() {
        let bytes = vec![b'a'; MAX_KEYMAP_SIZE];

        let text = read_keymap_text(file_with(&bytes), MAX_KEYMAP_SIZE as u32).unwrap();

        assert_eq!(text.len(), MAX_KEYMAP_SIZE);
    }

    #[test]
    fn a_file_shorter_than_the_announced_size_is_an_error() {
        let error = read_keymap_text(file_with(b"xkb_keymap {};\0"), 4096).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn a_keymap_that_is_not_utf8_is_refused() {
        let error = read_keymap_text(file_with(&[0xff, 0xfe, b'a', 0]), 4).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_file_that_cannot_be_read_at_an_offset_is_an_error() {
        let (read_end, _write_end) = pipe().unwrap();

        assert!(read_keymap_text(read_end, 16).is_err());
    }

    #[test]
    fn the_text_that_is_read_compiles_in_xkbcommon() {
        let keymap = b"xkb_keymap {\n\
            xkb_keycodes { <A> = 38; };\n\
            xkb_types { type \"ONE_LEVEL\" { modifiers = none; map[none] = Level1; }; };\n\
            xkb_compat { };\n\
            xkb_symbols { key <A> { [ a ] }; };\n\
            };\0";
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);

        let text = read_keymap_text(file_with(keymap), keymap.len() as u32).unwrap();
        let keymap = xkb::Keymap::new_from_string(
            &context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::COMPILE_NO_FLAGS,
        );

        assert!(keymap.is_some());
    }

    #[test]
    fn a_key_is_shifted_by_eight_for_xkbcommon() {
        assert_eq!(xkb_keycode(0).unwrap().raw(), 8);
        assert_eq!(xkb_keycode(30).unwrap().raw(), 38);
        assert_eq!(xkb_keycode(u32::MAX - 8).unwrap().raw(), u32::MAX);
    }

    #[test]
    fn a_key_that_would_overflow_when_shifted_is_refused() {
        assert!(xkb_keycode(u32::MAX - 7).is_none());
        assert!(xkb_keycode(u32::MAX).is_none());
    }

    #[test]
    fn a_repeat_info_is_kept() {
        match repeat_info(25, 600) {
            Some(RepeatInfo::Repeat { rate, delay }) => {
                assert_eq!((rate.get(), delay), (25, 600));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn a_rate_of_zero_disables_the_repetition_whatever_the_delay() {
        assert!(matches!(repeat_info(0, 600), Some(RepeatInfo::Disable)));
        assert!(matches!(repeat_info(0, -1), Some(RepeatInfo::Disable)));
    }

    #[test]
    fn a_negative_rate_or_delay_is_refused() {
        assert!(repeat_info(-1, 600).is_none());
        assert!(repeat_info(i32::MIN, 600).is_none());
        assert!(repeat_info(25, -1).is_none());
    }

    #[test]
    fn a_rate_that_would_keep_the_loop_busy_is_lowered() {
        match repeat_info(i32::MAX, 0) {
            Some(RepeatInfo::Repeat { rate, .. }) => assert_eq!(rate.get(), MAX_REPEAT_RATE),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn the_first_event_is_reported_once() {
        let first_event = AtomicBool::new(false);

        assert!(is_first_event(&first_event));
        assert!(!is_first_event(&first_event));
        assert!(!is_first_event(&first_event));
    }
}
