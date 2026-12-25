// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext-image-copy-capture-v1` with the sources of `ext-image-capture-source-v1`: asking the
//! compositor for pictures of a screen or of a window, into a buffer that the client makes.
//!
//! [`ImageCopyCaptureState`] binds the globals and makes sources and sessions. What a session
//! says of the buffers it accepts, and how a frame ended, go to an [`ImageCopyCaptureHandler`]
//! as numbers and lists, already read and bounded; what to keep and which buffer to make is the
//! client's. The buffer itself (a `dmabuf`, a `wl_shm` pool) is not made here.

use crate::globals::GlobalData;
use crate::reexports::client::{
    globals::{BindError, GlobalList},
    protocol::wl_output::WlOutput,
    Dispatch, QueueHandle, WEnum,
};
use crate::reexports::protocols::ext::{
    foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    image_capture_source::v1::client::{
        ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
        ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_frame_v1::{ExtImageCopyCaptureFrameV1, FailureReason},
        ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options},
        ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1,
    },
};

mod events;

pub use events::{device_of, modifiers_of, MOST_MODIFIERS};

/// What a session and its frames say. A client keeps what it needs of it.
pub trait ImageCopyCaptureHandler: Sized {
    /// The size, in pixels, of the buffer the session wants. It starts a new batch of what the
    /// session allows.
    fn buffer_size(&mut self, session: &ExtImageCopyCaptureSessionV1, width: u32, height: u32);
    /// The device (`dev_t`) of the card the compositor draws with, if the message was one.
    fn dmabuf_device(&mut self, session: &ExtImageCopyCaptureSessionV1, device: Option<u64>);
    /// A format (`fourcc`) the session can draw into, with its modifiers (at most
    /// [`MOST_MODIFIERS`]; none when the list was not a whole number of them).
    fn dmabuf_format(
        &mut self,
        session: &ExtImageCopyCaptureSessionV1,
        format: u32,
        modifiers: Vec<u64>,
    );
    /// What the session allows has all been said.
    fn session_done(&mut self, session: &ExtImageCopyCaptureSessionV1);
    /// The session is over: the compositor will take no more frames in it.
    fn session_stopped(&mut self, session: &ExtImageCopyCaptureSessionV1);
    /// The buffer has the picture.
    fn frame_ready(&mut self, frame: &ExtImageCopyCaptureFrameV1);
    /// The frame came to nothing.
    fn frame_failed(&mut self, frame: &ExtImageCopyCaptureFrameV1, reason: WEnum<FailureReason>);
}

/// The globals of capture, bound.
#[derive(Debug)]
pub struct ImageCopyCaptureState {
    copy: ExtImageCopyCaptureManagerV1,
    outputs: ExtOutputImageCaptureSourceManagerV1,
    /// None when the compositor does not offer windows: a screen can still be captured.
    toplevels: Option<ExtForeignToplevelImageCaptureSourceManagerV1>,
}

impl ImageCopyCaptureState {
    /// Binds the manager of capture and the source of screens, which are needed, and the source
    /// of windows, which is not.
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Result<Self, BindError>
    where
        D: Dispatch<ExtImageCopyCaptureManagerV1, GlobalData>
            + Dispatch<ExtOutputImageCaptureSourceManagerV1, GlobalData>
            + Dispatch<ExtForeignToplevelImageCaptureSourceManagerV1, GlobalData>
            + 'static,
    {
        let copy = globals.bind(qh, 1..=1, GlobalData)?;
        let outputs = globals.bind(qh, 1..=1, GlobalData)?;
        let toplevels = globals.bind(qh, 1..=1, GlobalData).ok();
        Ok(Self { copy, outputs, toplevels })
    }

    /// Whether the compositor lets the client capture a window.
    pub fn has_windows(&self) -> bool {
        self.toplevels.is_some()
    }

    /// A source made of a screen.
    pub fn create_output_source<D>(
        &self,
        output: &WlOutput,
        qh: &QueueHandle<D>,
    ) -> ExtImageCaptureSourceV1
    where
        D: Dispatch<ExtImageCaptureSourceV1, GlobalData> + 'static,
    {
        self.outputs.create_source(output, qh, GlobalData)
    }

    /// A source made of a window, by the handle of the list of windows. None when the compositor
    /// offers no windows.
    pub fn create_window_source<D>(
        &self,
        window: &ExtForeignToplevelHandleV1,
        qh: &QueueHandle<D>,
    ) -> Option<ExtImageCaptureSourceV1>
    where
        D: Dispatch<ExtImageCaptureSourceV1, GlobalData> + 'static,
    {
        let manager = self.toplevels.as_ref()?;
        Some(manager.create_source(window, qh, GlobalData))
    }

    /// A session that captures `source`, with the pointer drawn if `options` says so.
    pub fn create_session<D>(
        &self,
        source: &ExtImageCaptureSourceV1,
        options: Options,
        qh: &QueueHandle<D>,
    ) -> ExtImageCopyCaptureSessionV1
    where
        D: Dispatch<ExtImageCopyCaptureSessionV1, GlobalData> + 'static,
    {
        self.copy.create_session(source, options, qh, GlobalData)
    }

    /// A frame of `session`: the client attaches its buffer to it and calls `capture`.
    pub fn create_frame<D>(
        session: &ExtImageCopyCaptureSessionV1,
        qh: &QueueHandle<D>,
    ) -> ExtImageCopyCaptureFrameV1
    where
        D: Dispatch<ExtImageCopyCaptureFrameV1, GlobalData> + 'static,
    {
        session.create_frame(qh, GlobalData)
    }
}

#[macro_export]
macro_rules! delegate_image_copy_capture {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1: $crate::globals::GlobalData
            ] => $crate::image_copy_capture::ImageCopyCaptureState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1: $crate::globals::GlobalData
            ] => $crate::image_copy_capture::ImageCopyCaptureState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1: $crate::globals::GlobalData
            ] => $crate::image_copy_capture::ImageCopyCaptureState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1: $crate::globals::GlobalData
            ] => $crate::image_copy_capture::ImageCopyCaptureState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1: $crate::globals::GlobalData
            ] => $crate::image_copy_capture::ImageCopyCaptureState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1: $crate::globals::GlobalData
            ] => $crate::image_copy_capture::ImageCopyCaptureState);
    };
}
