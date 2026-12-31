# What the dashboard in Rust needs on NixOS (spec 085): run `nix-shell`, then `make`.
# `make check` and `make format` also need clippy and rustfmt: `nix-shell --arg lints true`.
# Those are not in the cache of NixOS, so Nix compiles them, which takes about 4 GB of memory.
{ pkgs ? import <nixpkgs> { }, lints ? false }:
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
    rust.rustc
  ] ++ pkgs.lib.optionals lints [ rust.clippy rust.rustfmt ];
  buildInputs = libraries;
  # GPUI looks for these when it runs, not only when it is built.
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;
}
