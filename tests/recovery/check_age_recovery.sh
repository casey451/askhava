#!/usr/bin/env bash
# PRIV-024, D-7711. Check the workspace recipient against age 0.11.5 exports.
# Run with --offline when both releases are already in the Cargo cache.
# The old library and its temporary lockfile stay outside the product workspace.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
mkdir "$scratch/src"
cat >"$scratch/Cargo.toml" <<'TOML'
[package]
name = "check-age-recovery"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
old_age = { package = "age", version = "=0.11.5", default-features = false }
TOML
grep '^age = ' "$root/Cargo.toml" >>"$scratch/Cargo.toml"
cat >"$scratch/src/main.rs" <<'RUST'
use old_age::secrecy::ExposeSecret;

fn read_identity(key: &old_age::x25519::Identity) -> age::x25519::Identity {
    key.to_string().expose_secret().parse().expect("read the old offline identity")
}

fn main() {
    // Never write the disposable identity to disk or display it.
    let original = old_age::x25519::Identity::generate();
    let plain = b"PGDMP synthetic Laftly export for PRIV-024\n".repeat(2048);
    let sealed = old_age::encrypt(&original.to_public(), &plain).expect("seal with age 0.11.5");
    let restored = read_identity(&original);
    let opened = age::decrypt(&restored, &sealed).expect("open the old export");
    assert_eq!(opened, plain);
    let unrelated = read_identity(&old_age::x25519::Identity::generate());
    assert!(age::decrypt(&unrelated, &sealed).is_err());
    println!("Old export restored byte for byte and unrelated identity rejected.");
}
RUST
CARGO_TARGET_DIR="$scratch/target" CARGO_PROFILE_DEV_DEBUG=0 \
    cargo run --manifest-path "$scratch/Cargo.toml" "$@"
