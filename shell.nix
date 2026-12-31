# What the dashboard in Rust needs on NixOS (spec 085): run `nix-shell`, then `make`.
{ pkgs ? import <nixpkgs> { } }:
let
  rust = pkgs.rust_1_100.packages.stable;
  libraries = with pkgs; [
    fontconfig
    freetype
    libx11
    libxcb
    libxkbcommon
    vulkan-loader
    wayland
  ];
in
pkgs.mkShell {
  nativeBuildInputs = [
    pkgs.gnumake
    pkgs.pkg-config
    rust.cargo
    rust.clippy
    rust.rustc
    rust.rustfmt
  ];
  buildInputs = libraries;
  # GPUI looks for these when it runs, not only when it is built.
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;
}
