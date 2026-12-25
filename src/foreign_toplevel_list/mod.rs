// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext_foreign_toplevel_list_v1`: the list of the windows of the compositor, for the programs
//! that may see them (a portal, a recorder). Nothing here acts on a window: the handles that
//! come are what a source of capture is made from.
//!
//! The events go to a [`ForeignToplevelListHandler`] one by one, with the text already cut
//! (see [`LONGEST_TEXT`]). How many windows to keep is the client's: the compositor may list
//! any number.

use crate::globals::GlobalData;
use crate::reexports::client::{
    event_created_child,
    globals::{BindError, GlobalList},
    Connection, Dispatch, QueueHandle,
};
use crate::reexports::protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};

/// The longest title, name of a program or identifier given on, in bytes. A longer one is cut.
pub const LONGEST_TEXT: usize = 1024;

/// What the compositor says of its windows.
pub trait ForeignToplevelListHandler: Sized {
    /// A window exists. It says what it is with the events that follow, until `done`.
    fn toplevel_added(&mut self, handle: ExtForeignToplevelHandleV1);
    /// The title of the window.
    fn title(&mut self, handle: &ExtForeignToplevelHandleV1, title: String);
    /// The name the program that has the window gives itself.
    fn app_id(&mut self, handle: &ExtForeignToplevelHandleV1, app_id: String);
    /// What tells the window from any other for as long as it lives.
    fn identifier(&mut self, handle: &ExtForeignToplevelHandleV1, identifier: String);
    /// What changed of the window has all been said.
    fn done(&mut self, _handle: &ExtForeignToplevelHandleV1) {}
    /// The window is gone. The handler destroys the handle when it has no use for it.
    fn closed(&mut self, handle: &ExtForeignToplevelHandleV1);
    /// The compositor will list no more windows.
    fn finished(&mut self) {}
}

/// The global `ext_foreign_toplevel_list_v1`, bound. It asks the compositor to stop when it is
/// dropped.
#[derive(Debug)]
pub struct ForeignToplevelListState {
    list: ExtForeignToplevelListV1,
}

impl ForeignToplevelListState {
    /// Binds the list. It fails when the compositor lists no windows.
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Result<Self, BindError>
    where
        D: Dispatch<ExtForeignToplevelListV1, GlobalData, D> + 'static,
    {
        let list = globals.bind(qh, 1..=1, GlobalData)?;
        Ok(Self { list })
    }

    /// The underlying wayland object.
    pub fn list(&self) -> &ExtForeignToplevelListV1 {
        &self.list
    }
}

impl Drop for ForeignToplevelListState {
    fn drop(&mut self) {
        self.list.stop();
    }
}

impl<D> Dispatch<ExtForeignToplevelListV1, GlobalData, D> for ForeignToplevelListState
where
    D: Dispatch<ExtForeignToplevelListV1, GlobalData>
        + Dispatch<ExtForeignToplevelHandleV1, GlobalData>
        + ForeignToplevelListHandler
        + 'static,
{
    event_created_child!(D, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, GlobalData),
    ]);

    fn event(
        state: &mut D,
        _: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_foreign_toplevel_list_v1::Event;
        match event {
            Event::Toplevel { toplevel } => state.toplevel_added(toplevel),
            Event::Finished => state.finished(),
            _ => {}
        }
    }
}

impl<D> Dispatch<ExtForeignToplevelHandleV1, GlobalData, D> for ForeignToplevelListState
where
    D: Dispatch<ExtForeignToplevelHandleV1, GlobalData> + ForeignToplevelListHandler,
{
    fn event(
        state: &mut D,
        handle: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use crate::bounded::cut;
        use ext_foreign_toplevel_handle_v1::Event;
        match event {
            Event::Title { title } => state.title(handle, cut(title, LONGEST_TEXT)),
            Event::AppId { app_id } => state.app_id(handle, cut(app_id, LONGEST_TEXT)),
            Event::Identifier { identifier } => {
                state.identifier(handle, cut(identifier, LONGEST_TEXT));
            }
            Event::Done => state.done(handle),
            Event::Closed => state.closed(handle),
            _ => {}
        }
    }
}

#[macro_export]
macro_rules! delegate_foreign_toplevel_list {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1: $crate::globals::GlobalData
            ] => $crate::foreign_toplevel_list::ForeignToplevelListState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1: $crate::globals::GlobalData
            ] => $crate::foreign_toplevel_list::ForeignToplevelListState);
    };
}
