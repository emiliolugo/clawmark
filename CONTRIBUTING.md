# Contributing

- Pull requests are welcome.
- For major changes or new features, open an issue first to discuss the change. Small changes don't need one.
- Build and test from the repo before working:

```sh
git clone https://github.com/emiliolugo/clawmark.git
cd clawmark
cargo build
```

- After changes, run the same checks CI runs — a PR won't pass review with a red pipeline:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
cargo build --release --locked
```

  Formatting is checked first, so run `cargo fmt` before pushing. Clippy runs at the crate's `pedantic` level with warnings denied, and a separate CI job verifies the build on the minimum supported Rust version declared in `Cargo.toml`.

- Update tests as appropriate.
