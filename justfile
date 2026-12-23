set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# Every plugin but `hosted-host`, which needs the Dioxus fork's `hosted`.
plugins := "--features app-info,appearance,auth,axum,back-button,biometrics,bluetooth-devices,camera-microphone,clipboard,deep-links,external-url,file-sharing,foreground-service,geolocation,haptics,in-app-purchases,location-recorder,media,notifications,push-notifications,safe-area,storage,updater,updater-install"

default:
    @just --list

setup:
    lefthook install

format:
    cargo fmt --manifest-path testbed/Cargo.toml
    cargo fmt --all

format-check:
    cargo fmt --manifest-path testbed/Cargo.toml -- --check
    cargo fmt --all -- --check

check:
    cargo check
    cargo check {{plugins}}
    cargo check {{plugins}} --target wasm32-unknown-unknown
    cargo check --all-features --features dioxus/hosted
    cargo check --all-features --features dioxus/hosted --target wasm32-unknown-unknown

lint:
    cargo clippy --all-targets --no-deps
    cargo clippy --all-targets --all-features --features dioxus/hosted --no-deps

lint-strict:
    cargo clippy --all-targets --no-deps -- -D warnings
    cargo clippy {{plugins}} --no-deps -- -D warnings
    cargo clippy {{plugins}} --target wasm32-unknown-unknown --no-deps -- -D warnings
    cargo clippy --all-targets --all-features --features dioxus/hosted --no-deps -- -D warnings
    cargo clippy --all-features --features dioxus/hosted --target wasm32-unknown-unknown --no-deps -- -D warnings

test:
    cargo nextest run
    cargo nextest run --all-features --features dioxus/hosted
    cargo test --doc --all-features --features dioxus/hosted

spell:
    typos

security:
    cargo deny check

pre-push: format-check check lint-strict test spell

quality: pre-push

package-check:
    cargo package --allow-dirty

ci: quality security package-check

package:
    cargo package

# Readability rules inside RSX, checked without rewriting source.
style-check:
    node scripts/rust-style.mjs

style-report:
    node scripts/rust-style.mjs --report

style-test:
    node --test scripts/rust-style.test.mjs

# The Swift bindings, which only an iOS build compiles (needs macOS).
check-ios:
    cargo clippy --target aarch64-apple-ios --all-features --features dioxus/hosted --no-deps -- -D warnings
    cargo clippy --target aarch64-apple-ios --no-deps --features "appearance back-button clipboard external-url media storage" -- -D warnings
    cargo clippy --target aarch64-apple-ios {{plugins}} --no-deps -- -D warnings
    scripts/check-swift-subset.sh

# The native-only testbed must be checked on a supported platform target.
lint-testbed-android:
    cargo clippy --manifest-path testbed/Cargo.toml --target aarch64-linux-android --all-targets --no-deps -- -D warnings
