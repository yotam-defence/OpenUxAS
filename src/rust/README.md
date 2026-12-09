# UxAS Rust workspace

Rust port of parts of UxAS, built as a Cargo workspace.

| Crate | Ada origin | Contents |
|-------|------------|----------|
| `uxas-common` | `src/ada/src/common` | string constants, sentinel serial buffer, configuration manager (XML via `roxmltree`) |
| `uxas-rust` | `src/ada/src/main` | the `uxas-rust` launcher (`-cfgPath <file>`, `--dry-run`) |

## Building and testing

```sh
make rust        # cargo build --workspace --release
make rust-test   # cargo test --workspace
make rust-lint   # cargo clippy ... -D warnings and cargo fmt --check
```

or run `cargo` directly in this directory. CI is defined in
`.github/workflows/uxas-rust.yaml`.

## Running

```sh
cargo run -p uxas-rust -- -cfgPath ../../examples/02a_Ada_WaterwaySearch/cfg_ada.xml --dry-run
```

`--dry-run` parses the configuration and prints the services that would be
launched. Starting services is not possible yet: the services are not ported.

Generate the API documentation with `cargo doc --workspace --no-deps --open`.
