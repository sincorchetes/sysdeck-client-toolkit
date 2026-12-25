// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext_idle_notifier_v1`: being told that nobody has used a seat for a while, and that somebody
//! is back. Nothing is drawn and nothing else of the compositor is touched. A program that
//! inhibits idleness (a video) is respected by the compositor, not here.
//!
//! A client asks for one notification for each time it wants to hear of, and gives each a tag
//! of its own type (`IdleNotifyHandler::Tag`); the handler is given the tag back, so it need not
//! keep the notifications to know which one spoke.

use crate::globals::GlobalData;
use crate::reexports::client::{
    globals::{BindError, GlobalList},
    protocol::wl_seat::WlSeat,
    Connection, Dispatch, Proxy, QueueHandle,
};
use crate::reexports::protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

/// What the compositor says of the idleness of a seat.
pub trait IdleNotifyHandler: Sized {
    /// What the client puts on a notification to know it again.
    type Tag: Copy + Send + Sync + 'static;

    /// The seat has been idle for as long as the notification asked.
    fn idled(&mut self, tag: Self::Tag);
    /// Somebody used the seat again.
    fn resumed(&mut self, tag: Self::Tag);
}

/// The user data of a notification: the tag its client gave it.
#[derive(Debug)]
pub struct IdleNotificationData<T> {
    tag: T,
}

/// The global `ext_idle_notifier_v1`, bound. It is destroyed when it is dropped; the
/// notifications already made go on.
#[derive(Debug)]
pub struct IdleNotifierState {
    notifier: ExtIdleNotifierV1,
}

impl IdleNotifierState {
    /// Binds the notifier. It fails when the compositor cannot tell of idleness.
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Result<Self, BindError>
    where
        D: Dispatch<ExtIdleNotifierV1, GlobalData, D> + 'static,
    {
        let notifier = globals.bind(qh, 1..=1, GlobalData)?;
        Ok(Self { notifier })
    }

    /// The underlying wayland object.
    pub fn idle_notifier(&self) -> &ExtIdleNotifierV1 {
        &self.notifier
    }

    /// Asks to be told when `seat` has been idle for `timeout_ms`. The client destroys the
    /// notification when it does not want it any more.
    pub fn get_idle_notification<D>(
        &self,
        seat: &WlSeat,
        timeout_ms: u32,
        qh: &QueueHandle<D>,
        tag: D::Tag,
    ) -> ExtIdleNotificationV1
    where
        D: IdleNotifyHandler
            + Dispatch<ExtIdleNotificationV1, IdleNotificationData<D::Tag>>
            + 'static,
    {
        self.notifier.get_idle_notification(timeout_ms, seat, qh, IdleNotificationData { tag })
    }
}

impl Drop for IdleNotifierState {
    fn drop(&mut self) {
        self.notifier.destroy();
    }
}

impl<D> Dispatch<ExtIdleNotifierV1, GlobalData, D> for IdleNotifierState
where
    D: Dispatch<ExtIdleNotifierV1, GlobalData>,
{
    fn event(
        _: &mut D,
        _: &ExtIdleNotifierV1,
        _: <ExtIdleNotifierV1 as Proxy>::Event,
        _: &GlobalData,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        // The notifier has no events.
    }
}

impl<D> Dispatch<ExtIdleNotificationV1, IdleNotificationData<D::Tag>, D> for IdleNotifierState
where
    D: Dispatch<ExtIdleNotificationV1, IdleNotificationData<D::Tag>> + IdleNotifyHandler,
{
    fn event(
        state: &mut D,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        data: &IdleNotificationData<D::Tag>,
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
        use ext_idle_notification_v1::Event;
        match event {
            Event::Idled => state.idled(data.tag),
            Event::Resumed => state.resumed(data.tag),
            _ => {}
        }
    }
}

#[macro_export]
macro_rules! delegate_idle_notify {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1: $crate::globals::GlobalData
            ] => $crate::idle_notify::IdleNotifierState);
        $crate::reexports::client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                $crate::reexports::protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::ExtIdleNotificationV1: $crate::idle_notify::IdleNotificationData<<$ty as $crate::idle_notify::IdleNotifyHandler>::Tag>
            ] => $crate::idle_notify::IdleNotifierState);
    };
}
