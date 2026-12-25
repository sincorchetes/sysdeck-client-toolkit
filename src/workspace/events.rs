// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The events of a workspace and of a group, given to the handler.

use crate::globals::GlobalData;
use crate::reexports::client::{Connection, Dispatch, QueueHandle, WEnum};
use crate::reexports::protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::{self, ExtWorkspaceGroupHandleV1},
    ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1},
};

use super::{WorkspaceHandler, WorkspaceManagerState, LONGEST_NAME};

/// `name`, cut to [`LONGEST_NAME`] bytes at a character, never in the middle of one.
pub(super) fn bounded(mut name: String) -> String {
    if name.len() > LONGEST_NAME {
        let mut end = LONGEST_NAME;
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        name.truncate(end);
    }
    name
}

impl<D> Dispatch<ExtWorkspaceHandleV1, GlobalData, D> for WorkspaceManagerState
where
    D: Dispatch<ExtWorkspaceHandleV1, GlobalData> + WorkspaceHandler,
{
    fn event(
        state: &mut D,
        workspace: &ExtWorkspaceHandleV1,
        event: ext_workspace_handle_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_workspace_handle_v1::Event;
        match event {
            Event::Name { name } => state.workspace_name(workspace, bounded(name)),
            Event::State { state: WEnum::Value(flags) } => state.workspace_state(workspace, flags),
            Event::Removed => state.workspace_removed(workspace),
            _ => {}
        }
    }
}

impl<D> Dispatch<ExtWorkspaceGroupHandleV1, GlobalData, D> for WorkspaceManagerState
where
    D: Dispatch<ExtWorkspaceGroupHandleV1, GlobalData> + WorkspaceHandler,
{
    fn event(
        state: &mut D,
        group: &ExtWorkspaceGroupHandleV1,
        event: ext_workspace_group_handle_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_workspace_group_handle_v1::Event;
        match event {
            Event::OutputEnter { output } => state.group_output_enter(group, output),
            Event::OutputLeave { output } => state.group_output_leave(group, output),
            Event::WorkspaceEnter { workspace } => state.group_workspace_enter(group, &workspace),
            Event::WorkspaceLeave { workspace } => state.group_workspace_leave(group, &workspace),
            Event::Removed => state.group_removed(group),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_name_is_kept_whole() {
        assert_eq!(bounded("web".into()), "web");
        assert_eq!(bounded("a".repeat(LONGEST_NAME)), "a".repeat(LONGEST_NAME));
    }

    #[test]
    fn a_long_name_is_cut_to_the_limit() {
        assert_eq!(bounded("a".repeat(LONGEST_NAME + 40)), "a".repeat(LONGEST_NAME));
    }

    #[test]
    fn a_name_is_never_cut_in_the_middle_of_a_character() {
        // 254 bytes, then a two-byte character that crosses the limit.
        let name = format!("{}é", "a".repeat(LONGEST_NAME - 1));
        assert_eq!(bounded(name), "a".repeat(LONGEST_NAME - 1));
    }
}
