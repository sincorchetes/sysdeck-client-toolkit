// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwlr_data_control_manager_v1`: following the selections of the session with no window, as a
//! clipboard manager does. This side only listens: it does not set a selection.

use crate::globals::GlobalData;
use crate::reexports::client::{
    globals::{BindError, GlobalList},
    protocol::wl_seat::WlSeat,
    Connection, Dispatch, Proxy, QueueHandle,
};
use crate::reexports::protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
    zwlr_data_control_offer_v1::{self, ZwlrDataControlOfferV1},
};

pub mod device;
pub mod offer;

use self::{
    device::{DataControlDevice, DataControlDeviceData},
    offer::DataControlOfferData,
};

/// The global `zwlr_data_control_manager_v1`, bound.
#[derive(Debug)]
pub struct DataControlManagerState {
    manager: ZwlrDataControlManagerV1,
}

impl DataControlManagerState {
    /// Binds the manager. Version 2 adds the primary selection, and the compositor may have
    /// only version 1.
    pub fn bind<State>(globals: &GlobalList, qh: &QueueHandle<State>) -> Result<Self, BindError>
    where
        State: Dispatch<ZwlrDataControlManagerV1, GlobalData, State> + 'static,
    {
        let manager = globals.bind(qh, 1..=2, GlobalData)?;
        Ok(Self { manager })
    }

    /// The underlying wayland object.
    pub fn data_control_manager(&self) -> &ZwlrDataControlManagerV1 {
        &self.manager
    }

    /// The device that follows the selections of `seat`.
    pub fn get_data_device<State>(
        &self,
        qh: &QueueHandle<State>,
        seat: &WlSeat,
    ) -> DataControlDevice
    where
        State: Dispatch<ZwlrDataControlDeviceV1, DataControlDeviceData, State> + 'static,
    {
        let data = DataControlDeviceData::new(seat.clone());
        DataControlDevice { device: self.manager.get_data_device(seat, qh, data) }
    }
}

impl Drop for DataControlManagerState {
    fn drop(&mut self) {
        self.manager.destroy();
    }
}

impl<D> Dispatch<ZwlrDataControlManagerV1, GlobalData, D> for DataControlManagerState
where
    D: Dispatch<ZwlrDataControlManagerV1, GlobalData>,
{
    fn event(
        _: &mut D,
        _: &ZwlrDataControlManagerV1,
        _: <ZwlrDataControlManagerV1 as Proxy>::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        // The manager has no events.
    }
}

impl<D> Dispatch<ZwlrDataControlOfferV1, DataControlOfferData, D> for DataControlManagerState
where
    D: Dispatch<ZwlrDataControlOfferV1, DataControlOfferData>,
{
    fn event(
        _: &mut D,
        _: &ZwlrDataControlOfferV1,
        event: zwlr_data_control_offer_v1::Event,
        data: &DataControlOfferData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        if let zwlr_data_control_offer_v1::Event::Offer { mime_type } = event {
            data.add(mime_type);
        }
    }
}

#[macro_export]
macro_rules! delegate_data_control {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols_wlr::data_control::v1::client::zwlr_data_control_manager_v1::ZwlrDataControlManagerV1: $crate::globals::GlobalData
            ] => $crate::data_control::DataControlManagerState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols_wlr::data_control::v1::client::zwlr_data_control_device_v1::ZwlrDataControlDeviceV1: $crate::data_control::device::DataControlDeviceData
            ] => $crate::data_control::DataControlManagerState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1: $crate::data_control::offer::DataControlOfferData
            ] => $crate::data_control::DataControlManagerState);
    };
}
