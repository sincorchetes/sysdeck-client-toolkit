// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext_workspace_manager_v1`: what the compositor says of its workspaces and of the groups
//! (one for each screen) that hold them.
//!
//! The events are given to a [`WorkspaceHandler`] one by one, as they come; what to keep of
//! them is the client's. The handler gets the objects themselves, so it can tell them apart.
//! The requests are the client's too: it calls `activate` on a workspace it was given, and
//! `commit` on [`WorkspaceManagerState::workspace_manager`] to make them count. This module
//! sends none of them by itself, and `Drop` of the state only sends `stop`.

use crate::globals::GlobalData;
use crate::reexports::client::{
    globals::{BindError, GlobalList},
    protocol::wl_output::WlOutput,
    Connection, Dispatch, Proxy, QueueHandle,
};
use crate::reexports::protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1,
    ext_workspace_handle_v1::{ExtWorkspaceHandleV1, State},
    ext_workspace_manager_v1::{self, ExtWorkspaceManagerV1},
};

mod events;

/// The longest name of a workspace that is given on, in bytes. A longer one is cut.
pub const LONGEST_NAME: usize = 255;

/// What the compositor says of its workspaces. Everything that changed is said before
/// [`WorkspaceHandler::done`], so a client may draw only then.
pub trait WorkspaceHandler: Sized {
    /// A workspace exists. It is the handler's to destroy when it is removed.
    fn workspace_added(&mut self, workspace: ExtWorkspaceHandleV1);
    /// A group of workspaces exists, one for each screen.
    fn group_added(&mut self, group: ExtWorkspaceGroupHandleV1);
    /// The workspace has this name (cut to [`LONGEST_NAME`] bytes).
    fn workspace_name(&mut self, workspace: &ExtWorkspaceHandleV1, name: String);
    /// The workspace is in this state. A state that this version does not know is not said.
    fn workspace_state(&mut self, workspace: &ExtWorkspaceHandleV1, state: State);
    /// The workspace is gone. The handler destroys it.
    fn workspace_removed(&mut self, workspace: &ExtWorkspaceHandleV1);
    /// The group shows on this screen.
    fn group_output_enter(&mut self, group: &ExtWorkspaceGroupHandleV1, output: WlOutput);
    /// The group does not show on this screen any more.
    fn group_output_leave(&mut self, group: &ExtWorkspaceGroupHandleV1, output: WlOutput);
    /// The workspace is in the group.
    fn group_workspace_enter(
        &mut self,
        group: &ExtWorkspaceGroupHandleV1,
        workspace: &ExtWorkspaceHandleV1,
    );
    /// The workspace is not in its group any more.
    fn group_workspace_leave(
        &mut self,
        group: &ExtWorkspaceGroupHandleV1,
        workspace: &ExtWorkspaceHandleV1,
    );
    /// The group is gone. The handler destroys it.
    fn group_removed(&mut self, group: &ExtWorkspaceGroupHandleV1);
    /// Everything that changed has been said.
    fn done(&mut self);
}

/// The global `ext_workspace_manager_v1`, bound.
#[derive(Debug)]
pub struct WorkspaceManagerState {
    manager: ExtWorkspaceManagerV1,
}

impl WorkspaceManagerState {
    /// Binds the manager. It fails when the compositor has no workspaces to tell of.
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Result<Self, BindError>
    where
        D: Dispatch<ExtWorkspaceManagerV1, GlobalData, D> + 'static,
    {
        let manager = globals.bind(qh, 1..=1, GlobalData)?;
        Ok(Self { manager })
    }

    /// The underlying wayland object.
    pub fn workspace_manager(&self) -> &ExtWorkspaceManagerV1 {
        &self.manager
    }
}

impl Drop for WorkspaceManagerState {
    fn drop(&mut self) {
        self.manager.stop();
    }
}

impl<D> Dispatch<ExtWorkspaceManagerV1, GlobalData, D> for WorkspaceManagerState
where
    D: Dispatch<ExtWorkspaceManagerV1, GlobalData>
        + Dispatch<ExtWorkspaceGroupHandleV1, GlobalData>
        + Dispatch<ExtWorkspaceHandleV1, GlobalData>
        + WorkspaceHandler
        + 'static,
{
    crate::reexports::client::event_created_child!(D, ExtWorkspaceManagerV1, [
        ext_workspace_manager_v1::EVT_WORKSPACE_GROUP_OPCODE => (ExtWorkspaceGroupHandleV1, GlobalData),
        ext_workspace_manager_v1::EVT_WORKSPACE_OPCODE => (ExtWorkspaceHandleV1, GlobalData),
    ]);

    fn event(
        state: &mut D,
        _: &ExtWorkspaceManagerV1,
        event: <ExtWorkspaceManagerV1 as Proxy>::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_workspace_manager_v1::Event;
        match event {
            Event::Workspace { workspace } => state.workspace_added(workspace),
            Event::WorkspaceGroup { workspace_group } => state.group_added(workspace_group),
            Event::Done => state.done(),
            _ => {}
        }
    }
}

#[macro_export]
macro_rules! delegate_workspace {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::workspace::v1::client::ext_workspace_manager_v1::ExtWorkspaceManagerV1: $crate::globals::GlobalData
            ] => $crate::workspace::WorkspaceManagerState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1: $crate::globals::GlobalData
            ] => $crate::workspace::WorkspaceManagerState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::workspace::v1::client::ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1: $crate::globals::GlobalData
            ] => $crate::workspace::WorkspaceManagerState);
    };
}
