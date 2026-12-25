// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The device of `wlr-data-control` of a seat: it says when the selection changes.

use crate::reexports::client::{
    event_created_child, protocol::wl_seat::WlSeat, Connection, Dispatch, QueueHandle,
};
use crate::reexports::protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self, ZwlrDataControlDeviceV1},
    zwlr_data_control_offer_v1::ZwlrDataControlOfferV1,
};

use super::{
    offer::{DataControlOffer, DataControlOfferData},
    DataControlManagerState,
};

/// What the compositor says about the selections of a seat.
pub trait DataControlDeviceHandler: Sized {
    /// The clipboard has a new owner (`Some`), or nobody owns it any more (`None`). The offer is
    /// the handler's: it calls [`DataControlOffer::destroy`] when it is done with it.
    fn selection(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        offer: Option<DataControlOffer>,
    );

    /// The same for the primary selection, which the compositor only sends from version 2 on.
    fn primary_selection(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        offer: Option<DataControlOffer>,
    );

    /// The compositor took the device away: nothing more will come through it.
    fn finished(&mut self, conn: &Connection, qh: &QueueHandle<Self>);
}

/// The device of a seat. It is destroyed when it is dropped.
#[derive(Debug)]
pub struct DataControlDevice {
    pub(crate) device: ZwlrDataControlDeviceV1,
}

impl DataControlDevice {
    /// The underlying wayland object.
    pub fn inner(&self) -> &ZwlrDataControlDeviceV1 {
        &self.device
    }
}

impl Drop for DataControlDevice {
    fn drop(&mut self) {
        self.device.destroy();
    }
}

/// The user data of a [`ZwlrDataControlDeviceV1`].
#[derive(Debug)]
pub struct DataControlDeviceData {
    seat: WlSeat,
}

impl DataControlDeviceData {
    pub(crate) fn new(seat: WlSeat) -> Self {
        Self { seat }
    }

    /// The seat the device was made for.
    pub fn seat(&self) -> &WlSeat {
        &self.seat
    }
}

impl<State> Dispatch<ZwlrDataControlDeviceV1, DataControlDeviceData, State>
    for DataControlManagerState
where
    State: Dispatch<ZwlrDataControlDeviceV1, DataControlDeviceData>
        + Dispatch<ZwlrDataControlOfferV1, DataControlOfferData>
        + DataControlDeviceHandler
        + 'static,
{
    event_created_child!(State, ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ZwlrDataControlOfferV1, DataControlOfferData::default())
    ]);

    fn event(
        state: &mut State,
        _: &ZwlrDataControlDeviceV1,
        event: zwlr_data_control_device_v1::Event,
        _: &DataControlDeviceData,
        conn: &Connection,
        qh: &QueueHandle<State>,
    ) {
        use zwlr_data_control_device_v1::Event;
        match event {
            // The offer was already made, with its data, when the event came in.
            Event::DataOffer { .. } => {}
            Event::Selection { id } => state.selection(conn, qh, id.map(DataControlOffer::new)),
            Event::PrimarySelection { id } => {
                state.primary_selection(conn, qh, id.map(DataControlOffer::new))
            }
            Event::Finished => state.finished(conn, qh),
            _ => {}
        }
    }
}
