// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The events of a session and of a frame, read and given to the handler. Everything here comes
//! from the compositor: the lists are cut before they are read and a broken one is nothing.

use crate::globals::GlobalData;
use crate::reexports::client::{Connection, Dispatch, Proxy, QueueHandle};
use crate::reexports::protocols::ext::{
    image_capture_source::v1::client::{
        ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
        ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1},
        ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
        ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
    },
};

use super::{ImageCopyCaptureHandler, ImageCopyCaptureState};

/// The most modifiers kept from one `dmabuf_format` event.
pub const MOST_MODIFIERS: usize = 256;

/// The modifiers of one `dmabuf_format` event: an array of 64-bit numbers. A length that is not
/// a whole number of them is a broken message, and gives none.
pub fn modifiers_of(bytes: &[u8]) -> Vec<u64> {
    if !bytes.len().is_multiple_of(8) {
        return Vec::new();
    }
    let (numbers, _) = bytes.as_chunks::<8>();
    numbers.iter().take(MOST_MODIFIERS).map(|number| u64::from_ne_bytes(*number)).collect()
}

/// The device of a `dmabuf_device` event: a `dev_t`, 8 bytes or nothing.
pub fn device_of(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_ne_bytes(bytes.try_into().ok()?))
}

impl<D> Dispatch<ExtImageCopyCaptureSessionV1, GlobalData, D> for ImageCopyCaptureState
where
    D: Dispatch<ExtImageCopyCaptureSessionV1, GlobalData> + ImageCopyCaptureHandler,
{
    fn event(
        state: &mut D,
        session: &ExtImageCopyCaptureSessionV1,
        event: ext_image_copy_capture_session_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_image_copy_capture_session_v1::Event;
        match event {
            Event::BufferSize { width, height } => state.buffer_size(session, width, height),
            Event::DmabufDevice { device } => state.dmabuf_device(session, device_of(&device)),
            Event::DmabufFormat { format, modifiers } => {
                state.dmabuf_format(session, format, modifiers_of(&modifiers));
            }
            Event::Done => state.session_done(session),
            Event::Stopped => state.session_stopped(session),
            _ => {}
        }
    }
}

impl<D> Dispatch<ExtImageCopyCaptureFrameV1, GlobalData, D> for ImageCopyCaptureState
where
    D: Dispatch<ExtImageCopyCaptureFrameV1, GlobalData> + ImageCopyCaptureHandler,
{
    fn event(
        state: &mut D,
        frame: &ExtImageCopyCaptureFrameV1,
        event: ext_image_copy_capture_frame_v1::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_image_copy_capture_frame_v1::Event;
        match event {
            Event::Ready => state.frame_ready(frame),
            Event::Failed { reason } => state.frame_failed(frame, reason),
            // The transform, the damage and the time are not what a client of ours asks for.
            _ => {}
        }
    }
}

/// Answers for the objects that have no events: nothing is said, so nothing is done.
macro_rules! without_events {
    ($($proxy:ty),+ $(,)?) => {$(
        impl<D> Dispatch<$proxy, GlobalData, D> for ImageCopyCaptureState
        where
            D: Dispatch<$proxy, GlobalData>,
        {
            fn event(
                _: &mut D,
                _: &$proxy,
                _: <$proxy as Proxy>::Event,
                _: &GlobalData,
                _: &Connection,
                _: &QueueHandle<D>,
            ) {
            }
        }
    )+};
}

without_events!(
    ExtImageCopyCaptureManagerV1,
    ExtImageCaptureSourceV1,
    ExtOutputImageCaptureSourceManagerV1,
    ExtForeignToplevelImageCaptureSourceManagerV1,
);

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(numbers: &[u64]) -> Vec<u8> {
        numbers.iter().flat_map(|number| number.to_ne_bytes()).collect()
    }

    #[test]
    fn modifiers_are_read_in_order() {
        assert_eq!(modifiers_of(&bytes(&[0, 7, u64::MAX])), [0, 7, u64::MAX]);
        assert!(modifiers_of(&[]).is_empty());
    }

    #[test]
    fn a_list_that_is_not_whole_numbers_is_none() {
        let mut broken = bytes(&[1, 2]);
        broken.pop();
        assert!(modifiers_of(&broken).is_empty());
    }

    #[test]
    fn modifiers_stop_at_the_most() {
        let many = vec![9u64; MOST_MODIFIERS + 50];
        assert_eq!(modifiers_of(&bytes(&many)).len(), MOST_MODIFIERS);
    }

    #[test]
    fn a_device_is_eight_bytes_or_nothing() {
        assert_eq!(device_of(&226u64.to_ne_bytes()), Some(226));
        assert_eq!(device_of(&[1, 2, 3]), None);
        assert_eq!(device_of(&[]), None);
    }
}
