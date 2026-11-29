{
  description = "Formally verified allocators for embedded systems";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      flake-utils,
      rust-overlay,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        inherit (pkgs) lib callPackage;

        verifiers = lib.filterAttrs (_: lib.meta.availableOn pkgs.stdenv.hostPlatform) {
          miri = callPackage ./nix/miri.nix { };
          verus = callPackage ./nix/verus.nix { };
        };
      in
      {
        packages = verifiers;

        devShells.default = pkgs.mkShell {
          # proptest reads and writes its regression files, which Miri's
          # default isolation from the host refuses.
          MIRIFLAGS = "-Zmiri-disable-isolation";

          packages =
            with pkgs;
            [
              (callPackage ./nix/rust-toolchain.nix { })

              cargo-expand
              cargo-nextest
              cargo-mutants

              cargo-deny
              cargo-shear
              cargo-edit
            ]
            ++ lib.attrValues verifiers;
        };
      }
    );
}
