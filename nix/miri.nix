# cargo runs this `cargo-miri` for `cargo miri`; it hands the whole command to
# a nightly's cargo, as `cargo +nightly miri` would under rustup.
{
  rust-bin,
  writeShellApplication,
}:
writeShellApplication {
  name = "cargo-miri";
  runtimeInputs = [
    (rust-bin.selectLatestNightlyWith (
      toolchain:
      toolchain.minimal.override {
        extensions = [
          "miri"
          "rust-src"
        ];
      }
    ))
  ];
  text = ''exec cargo "$@"'';
}
