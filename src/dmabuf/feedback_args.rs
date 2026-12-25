// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Decoding of the arguments of the `zwp_linux_dmabuf_feedback_v1` events.
//!
//! Everything here comes from the compositor, so it is untrusted: sizes are bounded before
//! anything is allocated, and malformed data is an error, never a panic.

use super::{dev_t, DmabufFormat};
use std::{fs::File, io, mem, os::fd::OwnedFd, os::unix::fs::FileExt};

const FORMAT_ENTRY_SIZE: usize = mem::size_of::<DmabufFormat>();

/// The tranches name a format with a `u16`, so a longer table could not be indexed.
const MAX_FORMATS: usize = 1 << 16;

/// Reads the format table the compositor shares in `fd`.
///
/// The table is copied with `pread` instead of being mapped: a mapping of a file that the
/// compositor shrinks afterwards makes the client die with `SIGBUS`, and a copy cannot.
pub(super) fn read_format_table(fd: OwnedFd, size: u32) -> io::Result<Vec<DmabufFormat>> {
    let size = size as usize;
    if size > MAX_FORMATS * FORMAT_ENTRY_SIZE {
        return Err(invalid_data("the format table has more entries than a tranche can index"));
    }

    let mut bytes = vec![0; size];
    File::from(fd).read_exact_at(&mut bytes, 0)?;
    let (entries, rest) = bytes.as_chunks::<FORMAT_ENTRY_SIZE>();
    if !rest.is_empty() {
        return Err(invalid_data("the size of the format table is not a whole number of entries"));
    }
    Ok(entries.iter().map(decode_format).collect())
}

/// `entry` is one entry of the format table, in the layout of [`DmabufFormat`].
fn decode_format(entry: &[u8; FORMAT_ENTRY_SIZE]) -> DmabufFormat {
    let mut format = [0; 4];
    let mut modifier = [0; 8];
    format.copy_from_slice(&entry[..4]);
    modifier.copy_from_slice(&entry[8..]);
    DmabufFormat {
        format: u32::from_ne_bytes(format),
        _padding: 0,
        modifier: u64::from_ne_bytes(modifier),
    }
}

/// The `dev_t` of a `main_device` or `tranche_target_device` event, if it has the right size.
pub(super) fn parse_device(bytes: &[u8]) -> Option<dev_t> {
    let array = <[u8; mem::size_of::<dev_t>()]>::try_from(bytes).ok()?;
    Some(dev_t::from_ne_bytes(array))
}

/// The indices of a `tranche_formats` event, if it is a whole number of `u16`.
pub(super) fn parse_tranche_formats(bytes: &[u8]) -> Option<Vec<u16>> {
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    Some(pairs.iter().map(|pair| u16::from_ne_bytes(*pair)).collect())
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

    fn table_file(entries: &[(u32, u64)]) -> OwnedFd {
        let mut bytes = Vec::new();
        for (format, modifier) in entries {
            bytes.extend_from_slice(&format.to_ne_bytes());
            bytes.extend_from_slice(&0u32.to_ne_bytes());
            bytes.extend_from_slice(&modifier.to_ne_bytes());
        }
        file_with(&bytes)
    }

    fn file_with(bytes: &[u8]) -> OwnedFd {
        let fd = memfd_create("table", MemfdFlags::CLOEXEC).unwrap();
        let mut file = File::from(fd);
        file.write_all(bytes).unwrap();
        file.into()
    }

    #[test]
    fn a_format_table_is_read_entry_by_entry() {
        let fd = table_file(&[(0x34325258, 0), (0x34325241, 0x0100_0000_0000_0001)]);

        let table = read_format_table(fd, 2 * 16).unwrap();

        assert_eq!(table.len(), 2);
        assert_eq!((table[0].format, table[0].modifier), (0x34325258, 0));
        assert_eq!((table[1].format, table[1].modifier), (0x34325241, 0x0100_0000_0000_0001));
    }

    #[test]
    fn an_empty_format_table_has_no_entries() {
        assert!(read_format_table(file_with(&[]), 0).unwrap().is_empty());
    }

    #[test]
    fn a_size_that_is_not_a_whole_number_of_entries_is_an_error() {
        let error = read_format_table(file_with(&[0; 40]), 20).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_table_longer_than_a_tranche_can_index_is_refused_before_it_is_allocated() {
        let too_long = ((MAX_FORMATS + 1) * FORMAT_ENTRY_SIZE) as u32;

        let error = read_format_table(file_with(&[]), too_long).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn the_longest_table_a_tranche_can_index_is_read() {
        let size = (MAX_FORMATS * FORMAT_ENTRY_SIZE) as u32;

        let table = read_format_table(file_with(&vec![0; size as usize]), size).unwrap();

        assert_eq!(table.len(), MAX_FORMATS);
    }

    #[test]
    fn a_file_shorter_than_its_announced_size_is_an_error() {
        let error = read_format_table(table_file(&[(1, 2)]), 3 * 16).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn a_file_that_cannot_be_read_at_an_offset_is_an_error() {
        let (read_end, _write_end) = pipe().unwrap();

        assert!(read_format_table(read_end, 16).is_err());
    }

    #[test]
    fn a_device_is_read_when_it_has_the_size_of_a_dev_t() {
        let device: dev_t = 0x0000_00e2;

        assert_eq!(parse_device(&device.to_ne_bytes()), Some(device));
    }

    #[test]
    fn a_device_of_another_size_is_refused() {
        let size = mem::size_of::<dev_t>();

        assert_eq!(parse_device(&vec![0; size - 1]), None);
        assert_eq!(parse_device(&vec![0; size + 1]), None);
        assert_eq!(parse_device(&[]), None);
    }

    #[test]
    fn tranche_formats_are_read_as_indices() {
        let bytes: Vec<u8> =
            [3u16, 0, 65535].iter().flat_map(|index| index.to_ne_bytes()).collect();

        assert_eq!(parse_tranche_formats(&bytes), Some(vec![3, 0, 65535]));
        assert_eq!(parse_tranche_formats(&[]), Some(Vec::new()));
    }

    #[test]
    fn tranche_formats_with_a_byte_left_over_are_refused() {
        assert_eq!(parse_tranche_formats(&[1, 0, 2]), None);
    }
}
