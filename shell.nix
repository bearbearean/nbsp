{ pkgs, ... }:

let
  # Use Rustup to get our wanted Rust version from the toolchain file
  rustup-toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
in
pkgs.mkShell rec {
  packages = with pkgs; [
    rustup-toolchain
    cargo-make
    release-plz
    gh
    hl-log-viewer
    podman
    commitlint
    mdbook
    mdbook-linkcheck2
    cargo-nextest
    cargo-llvm-cov
    cargo-audit
  ];
}
