# sysdeck-client-toolkit

Toolkit for the Wayland clients of [sysdeck](https://github.com/sincorchetes/sysdeck), in Rust: the bar, the lock screen, the notifications, the screenshots, the portal and the clipboard. It is **based on the [client-toolkit of Smithay](https://github.com/Smithay/client-toolkit)** and is not meant for other programs.

## What it is

- The **client side** of Wayland: it complements `sysdeck-compositor`, the fork of Smithay that `sysdeck-wm` is built on, in the same way and with the same rules.
- It starts as Smithay's client-toolkit `0.19.2`, as it was, with the crate renamed. Protocols that the clients of sysdeck write by hand today over `wayland-client` (`data-control`, `ext-workspace`, `ext-image-copy-capture`, `ext-idle-notify`, `ext-foreign-toplevel-list`) are to move here one by one, and so is the client side of color management.
- The package is `sysdeck-client-toolkit` and the library is `sysdeck_client_toolkit`, so the code says `use sysdeck_client_toolkit::…`.

The rules of work (language, license, workflow, what goes in and what stays in each client) are in [`AGENTS.md`](AGENTS.md).

## Build

It needs `libxkbcommon` and `pkg-config` (feature `xkbcommon`, on by default). The shell of the [sysdeck](https://github.com/sincorchetes/sysdeck) repository (`devenv`) has them.

## Origin and license

sysdeck-client-toolkit began as a copy of the history of Smithay's client-toolkit up to `v0.19.2`, so every original author stays credited (the `.github` folder was left out of every commit; see [`NOTICE`](NOTICE)). It is not affiliated with or endorsed by Smithay.

- Code that comes from Smithay stays under the MIT license ([`LICENSE-MIT`](LICENSE-MIT)).
- Changes made here are licensed under the **GPL-3.0-or-later** ([`LICENSE`](LICENSE)).
- The combined work is distributed under the GPL-3.0-or-later, so a program that links against this crate must be GPL-compatible too.
- [`NOTICE`](NOTICE) has the details and the exact point where the GPL starts.
