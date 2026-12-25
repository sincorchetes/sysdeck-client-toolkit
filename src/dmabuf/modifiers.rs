// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The format and modifier pairs that version 3 of `linux-dmabuf` lists, one event each: kept
//! up to a limit, since the compositor is not trusted with memory.

use super::DmabufFormat;

/// The most format and modifier pairs kept from the events of version 3. A driver lists a few
/// hundred at most.
pub const MOST_V3_PAIRS: usize = 4096;

/// Adds a pair to the list, as long as there is room.
///
/// Returns `true` for the pair that fills the list, so that the caller can say, once, that the
/// ones that come after it are dropped.
pub(super) fn keep_modifier(list: &mut Vec<DmabufFormat>, format: u32, modifier: u64) -> bool {
    if list.len() >= MOST_V3_PAIRS {
        return false;
    }
    list.push(DmabufFormat { format, _padding: 0, modifier });
    list.len() == MOST_V3_PAIRS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_with_nothing_bound_has_no_version_and_no_pairs() {
        let state = super::super::DmabufState::default();
        assert_eq!(state.version(), None);
        assert!(state.modifiers().is_empty());
    }

    #[test]
    fn pairs_are_kept_in_the_order_they_come() {
        let mut list = Vec::new();
        keep_modifier(&mut list, 1, 10);
        keep_modifier(&mut list, 2, 20);
        let pairs: Vec<(u32, u64)> = list.iter().map(|pair| (pair.format, pair.modifier)).collect();
        assert_eq!(pairs, [(1, 10), (2, 20)]);
    }

    #[test]
    fn the_list_stops_at_the_most_and_keeps_the_ones_it_has() {
        let mut list = Vec::new();
        for number in 0..MOST_V3_PAIRS as u64 + 10 {
            keep_modifier(&mut list, 7, number);
        }
        assert_eq!(list.len(), MOST_V3_PAIRS);
        assert_eq!(list[MOST_V3_PAIRS - 1].modifier, MOST_V3_PAIRS as u64 - 1);
    }

    #[test]
    fn only_the_pair_that_fills_the_list_says_so() {
        let mut list = Vec::new();
        let mut filled = Vec::new();
        for number in 0..MOST_V3_PAIRS as u64 + 10 {
            if keep_modifier(&mut list, 7, number) {
                filled.push(number);
            }
        }
        assert_eq!(filled, [MOST_V3_PAIRS as u64 - 1]);
    }

    #[test]
    fn a_list_that_is_not_full_does_not_say_so() {
        let mut list = Vec::new();
        assert!(!keep_modifier(&mut list, 1, 10));
        assert!(!keep_modifier(&mut list, 2, 20));
    }
}
