// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a keyboard keeps in libxkbcommon, behind one lock.

use std::sync::{Mutex, MutexGuard, PoisonError};
use xkbcommon::xkb;

/// The objects of libxkbcommon that a keyboard owns.
///
/// They refer to each other with reference counts that are not atomic: a state holds its keymap,
/// and a keymap holds its context. The library has no locking of its own, so two threads that
/// touch objects of the same family at once race on those counts, even when each thread has its
/// own object. That is why the three live together behind a single `Mutex` instead of one each:
/// with one lock per object, dropping the old state under the lock of the state while a new
/// keymap takes a count of the context under the lock of the context was such a race.
///
/// Every object is created, changed and dropped with that lock held. A keymap that outlives the
/// lock (it is handed to the user) is dropped under it again.
pub(super) struct XkbState {
    pub(super) compose: Option<xkb::compose::State>,
    pub(super) state: Option<xkb::State>,
    pub(super) context: xkb::Context,
}

impl XkbState {
    pub(super) fn new(context: xkb::Context, state: Option<xkb::State>) -> Self {
        Self { compose: None, state, context }
    }
}

/// Locks `xkb`, taking its value back if a panic left it poisoned.
///
/// A panic cannot leave libxkbcommon half written: the objects are changed by calls into the C
/// library, and the panics that matter are the ones of the Rust code around them, between calls.
pub(super) fn lock(xkb: &Mutex<XkbState>) -> MutexGuard<'_, XkbState> {
    xkb.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn xkb_state() -> Mutex<XkbState> {
        Mutex::new(XkbState::new(xkb::Context::new(xkb::CONTEXT_NO_FLAGS), None))
    }

    #[test]
    fn a_new_state_has_no_keymap_and_no_compose() {
        let xkb = xkb_state();

        let xkb = lock(&xkb);

        assert!(xkb.state.is_none());
        assert!(xkb.compose.is_none());
    }

    #[test]
    fn the_lock_is_taken_again_after_a_panic_poisoned_it() {
        let xkb = xkb_state();
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = xkb.lock().unwrap();
            panic!("poison the lock");
        }));
        assert!(xkb.is_poisoned());

        let xkb = lock(&xkb);

        assert!(xkb.state.is_none());
    }
}
