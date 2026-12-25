# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Álvaro Castillo
{ pkgs, ... }:

{
  languages.rust = {
    enable = true;
    components = [ "rustc" "cargo" "clippy" "rustfmt" "rust-analyzer" ];
  };

  packages = with pkgs; [
    git
    gh
    pkg-config
    libxkbcommon # found with pkg-config by the `xkbcommon` feature
    fontconfig # found with pkg-config by font-kit, a dev-dependency of the examples
    cargo-audit # known vulnerabilities (RustSec) of what Cargo.lock names
    cargo-deny # licenses, advisories and sources of every dependency
  ];

  # The linker that cargo uses here is the one of devenv (clang with lld), not the wrapper of nix,
  # so it does not add the folders of the packages by itself: `-lxkbcommon` is found through this.
  env.LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.libxkbcommon ];

  # The examples load these when they run; nothing links against them.
  env.LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
    wayland
    libxkbcommon
    vulkan-loader
    libGL
  ]);

  scripts.t-unit.exec = "cargo test --lib \"$@\"";
  scripts.t-types.exec = "cargo clippy --lib -- -D warnings";
  scripts.t-examples.exec = "cargo check --examples";
  scripts.t-audit.exec = "cargo audit \"$@\"";
  scripts.t-deny.exec = "cargo deny check \"$@\"";

  enterShell = ''
    echo "sysdeck-client-toolkit dev shell — rustc $(rustc --version | cut -d' ' -f2)"
  '';
}
