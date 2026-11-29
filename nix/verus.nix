# Verus is built against one exact stable toolchain, which the release's
# version.json names, and would reach it through `rustup run`; the wrappers set
# up what rustup would instead.
{
  lib,
  stdenv,
  stdenvNoCC,
  makeWrapper,
  autoPatchelfHook,
  fetchzip,
  rust-bin,
}:
let
  # Must match vstd's version in Cargo.toml.
  version = "0.2026.11.22.1ce6a59";
  toolchain = rust-bin.stable."1.100.0".minimal;
  releases = {
    aarch64-darwin = {
      name = "arm64-macos";
      hash = "sha256-g2uMxH7RmlltTSkzeJ3DWyR6jNmTBTvMvm/Enxh5hLQ=";
    };
    x86_64-linux = {
      name = "x86-linux";
      hash = "sha256-y3E6cSjVg2Yw34KjQWZ1lEPgIHDErPEthzgPerGRzwg=";
    };
  };
  platform = releases.${stdenvNoCC.hostPlatform.system};
  src = fetchzip {
    url = "https://github.com/verus-lang/verus/releases/download/release%2F${version}/verus-${version}-${platform.name}.zip";
    inherit (platform) hash;
  };
  wrapperArgs = lib.escapeShellArgs (
    [
      "--set"
      "VERUS_USE_RUSTUP"
      "0"
      "--prefix"
      "PATH"
      ":"
      "${toolchain}/bin"
      "--set"
      "CARGO"
      "${toolchain}/bin/cargo"
    ]
    # rust_verify links the toolchain's librustc_driver without an rpath to it.
    # On Linux autoPatchelf adds one instead.
    ++ lib.optionals stdenvNoCC.hostPlatform.isDarwin [
      "--prefix"
      "DYLD_FALLBACK_LIBRARY_PATH"
      ":"
      "${toolchain}/lib"
    ]
  );
in
stdenvNoCC.mkDerivation {
  pname = "verus";
  inherit version src;

  nativeBuildInputs = [ makeWrapper ] ++ lib.optional stdenvNoCC.hostPlatform.isLinux autoPatchelfHook;
  buildInputs = lib.optionals stdenvNoCC.hostPlatform.isLinux [
    stdenv.cc.cc.lib
    toolchain
  ];

  # Verus finds rust_verify, vstd and z3 beside its own executable, so the
  # release directory is kept whole.
  installPhase = ''
    runHook preInstall
    mkdir -p $out/bin
    cp -r . $out/libexec
    for bin in verus cargo-verus; do
      wrapProgram $out/libexec/$bin ${wrapperArgs}
      ln -s $out/libexec/$bin $out/bin
    done
    runHook postInstall
  '';

  # Stripping would invalidate the release binaries' code signatures.
  dontStrip = true;

  meta.platforms = lib.attrNames releases;
}
