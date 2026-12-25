// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a program offers through `wlr-data-control`: the types it can give, and the way to ask
//! for one of them through a pipe.

use std::{
    os::fd::BorrowedFd,
    sync::{Mutex, PoisonError},
};

use crate::reexports::client::Proxy;
use crate::reexports::protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1;

/// The most types of one offer that are kept. The compositor is not trusted with memory: the
/// types beyond this are dropped.
pub const MOST_TYPES: usize = 256;

/// The longest type that is kept, in bytes. Longer ones are dropped.
pub const LONGEST_TYPE: usize = 255;

/// The types that the offer has said so far, as they came.
#[derive(Debug, Default)]
pub struct DataControlOfferData {
    types: Mutex<Vec<String>>,
}

impl DataControlOfferData {
    pub(crate) fn add(&self, mime_type: String) {
        let mut types = self.types.lock().unwrap_or_else(PoisonError::into_inner);
        keep(&mut types, mime_type);
    }

    fn types(&self) -> Vec<String> {
        self.types.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Adds a type unless there are too many already or it is too long.
fn keep(types: &mut Vec<String>, mime_type: String) {
    if types.len() < MOST_TYPES && mime_type.len() <= LONGEST_TYPE {
        types.push(mime_type);
    }
}

/// An offer of the selection. It is not destroyed when it is dropped: whoever gets it from the
/// handler calls [`DataControlOffer::destroy`] once it is done.
#[derive(Debug, Clone)]
pub struct DataControlOffer {
    offer: ZwlrDataControlOfferV1,
}

impl DataControlOffer {
    pub(crate) fn new(offer: ZwlrDataControlOfferV1) -> Self {
        Self { offer }
    }

    /// The types that the offer has, in the order they were said.
    pub fn mime_types(&self) -> Vec<String> {
        self.offer
            .data::<DataControlOfferData>()
            .map(DataControlOfferData::types)
            .unwrap_or_default()
    }

    /// Asks the program that owns the selection to write `mime_type` into the pipe whose write
    /// end is `fd`. The connection has to be flushed for the request to leave.
    pub fn receive(&self, mime_type: String, fd: BorrowedFd<'_>) {
        self.offer.receive(mime_type, fd);
    }

    /// Releases the offer.
    pub fn destroy(&self) {
        self.offer.destroy();
    }

    /// The underlying wayland object.
    pub fn inner(&self) -> &ZwlrDataControlOfferV1 {
        &self.offer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_types_in_the_order_they_come() {
        let data = DataControlOfferData::default();
        data.add("text/plain".into());
        data.add("image/png".into());
        assert_eq!(data.types(), ["text/plain", "image/png"]);
    }

    #[test]
    fn stops_at_the_most_types() {
        let data = DataControlOfferData::default();
        for number in 0..MOST_TYPES + 10 {
            data.add(format!("text/x-{number}"));
        }
        assert_eq!(data.types().len(), MOST_TYPES);
        assert_eq!(data.types()[MOST_TYPES - 1], format!("text/x-{}", MOST_TYPES - 1));
    }

    #[test]
    fn drops_a_type_longer_than_the_limit_and_keeps_one_of_exactly_the_limit() {
        let data = DataControlOfferData::default();
        data.add("a".repeat(LONGEST_TYPE + 1));
        data.add("b".repeat(LONGEST_TYPE));
        assert_eq!(data.types(), ["b".repeat(LONGEST_TYPE)]);
    }

    #[test]
    fn a_full_list_still_takes_the_last_free_place() {
        let mut types = vec![String::new(); MOST_TYPES - 1];
        keep(&mut types, "text/plain".into());
        assert_eq!(types.len(), MOST_TYPES);
        keep(&mut types, "text/html".into());
        assert_eq!(types.len(), MOST_TYPES);
    }
}
