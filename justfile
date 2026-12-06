# Carrova — single entry point for every workflow. `just --list` for help.

set shell := ["bash", "-euo", "pipefail", "-c"]
# Git Bash, not System32's WSL `bash.exe` (Windows searches System32 before PATH).
# shortcut: assumes Git's default install dir, fine for CI runners; make it configurable if a dev needs another path.
set windows-shell := ["C:/Program Files/Git/bin/bash.exe", "-euo", "pipefail", "-c"]

default:
    @just --list

# Fast inner loop: check + unit tests for one crate (or whole workspace)
dev crate="":
    if [ -n "{{crate}}" ]; then cargo check -p {{crate}} --all-targets && cargo test -p {{crate}}; else cargo check --workspace --all-targets; fi

# Build every crate and the CLI
build:
    cargo build --workspace

# Unit + integration tests (all features so test doubles compile)
test:
    cargo test --workspace --all-features --no-fail-fast

# Cross-check the Android-compatible crates (not in `ci`; needs the NDK:
# export ANDROID_NDK_HOME, e.g. ~/Android/Sdk/ndk/27.1.12297006).
android-check:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to the Android NDK root (r27 or newer)}"
    bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
    export CC_aarch64_linux_android="$bin/aarch64-linux-android29-clang"
    export AR_aarch64_linux_android="$bin/llvm-ar"
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
    cargo check -p carrova-platform -p carrova-core -p carrova-desktop --target aarch64-linux-android

# Run the app on a connected phone or emulator with hot reload (needs
# ANDROID_HOME and NDK_HOME). Gradle's daemons are stopped afterwards.
android-dev:
    #!/usr/bin/env bash
    set -euo pipefail
    trap '(cd apps/desktop/src-tauri/gen/android && ./gradlew --stop >/dev/null 2>&1) || true' EXIT
    pnpm --filter desktop tauri android dev

# Build an APK for `target` (aarch64, armv7, i686, x86_64). `debug` is signed
# with the debug key; `release` with the keystore at CARROVA_ANDROID_KEYSTORE
# (+ CARROVA_ANDROID_KEYSTORE_PASSWORD, CARROVA_ANDROID_KEY_ALIAS,
# CARROVA_ANDROID_KEY_PASSWORD; keys are never committed). Gradle's daemons
# are stopped afterwards.
android-build profile="debug" target="aarch64":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{profile}}" in
        debug) flags=(--debug) ;;
        release)
            : "${CARROVA_ANDROID_KEYSTORE:?set CARROVA_ANDROID_KEYSTORE (and its password/alias env) to sign a release}"
            flags=() ;;
        *) echo "profile must be debug or release" >&2; exit 1 ;;
    esac
    trap '(cd apps/desktop/src-tauri/gen/android && ./gradlew --stop >/dev/null 2>&1) || true' EXIT
    pnpm --filter desktop tauri android build --apk --target {{target}} "${flags[@]}"

# Build every plugin under plugins/ to plugins/<id>/plugin.wasm (+ host tests).
plugins:
    #!/usr/bin/env bash
    set -euo pipefail
    export CARGO_TARGET_DIR="$PWD/target/plugins"
    for dir in plugins/*/; do
        name="$(sed -n 's/^name = "\(.*\)"/\1/p' "$dir/Cargo.toml" | head -1)"
        cargo test --manifest-path "$dir/Cargo.toml" -q
        cargo build --manifest-path "$dir/Cargo.toml" --release --target wasm32-unknown-unknown
        cp "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/${name//-/_}.wasm" "$dir/plugin.wasm"
    done

# Fail if a committed plugin.wasm is not what its source builds to (CI + release).
plugins-check: plugins
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "$(git status --porcelain -- plugins)" ]; then
        git status --short -- plugins
        echo "plugins/ differs from a fresh build: run \`just plugins\` and commit the result" >&2
        exit 1
    fi

# Recipe fixture tests; optionally one app: `just fixtures git`
fixtures app="":
    CARROVA_FIXTURE_FILTER="{{app}}" cargo test -p carrova-recipe --test fixtures -- --nocapture

# Only crates without C build deps: blake3 (manifest) and ring (transport) need
# a target C toolchain, so everything above them is left to the macOS/Windows CI jobs.

# Cross-OS `cargo check` for macOS (arm64) and Windows from Linux.
# blake3 (via carrova-plugin → carrova-manifest) builds C/asm for the target;
# its pure-Rust path needs no target C toolchain here (native CI keeps SIMD).
check-targets:
    export CARGO_FEATURE_PURE=1; for target in aarch64-apple-darwin x86_64-pc-windows-msvc; do rustup target add "$target" && cargo check --target "$target" --all-targets -p carrova-platform -p carrova-recipe -p carrova-crypto -p carrova-plugin -p carrova-report; done

# macOS only: alias 127.0.0.2–80 on lo0 so transport tests can dial as distinct peers (sudo, until reboot)
macos-loopback:
    for i in $(seq 2 80); do sudo ifconfig lo0 alias "127.0.0.$i" up; done

# Validate every recipe in recipes/ (schema + policy issues)
recipes-validate:
    cargo run -q -p carrova-cli -- recipes validate recipes

# Ubuntu system packages for building the desktop crate (CI + fresh dev machines).
# GStreamer plugins: the AppImage bundles them from here (its call ringtone).
# libvpx-dev + libclang-dev: screen-share VP8 (vpx-rs runs bindgen);
# libpipewire-0.3-dev: Wayland screen capture (pipewire-rs runs bindgen).
setup-ubuntu:
    sudo apt-get update && sudo apt-get install -y --no-install-recommends libwebkit2gtk-4.1-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev librsvg2-dev libayatana-appindicator3-dev libxdo-dev gstreamer1.0-plugins-base gstreamer1.0-plugins-good libvpx-dev libclang-dev libpipewire-0.3-dev

# Format code
fmt:
    cargo fmt --all

# fmt check + clippy -D warnings + rustdoc -D warnings (broken/private doc links)
lint:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# Everything CI would run
ci: ci-portable bindings-check notices-check test-layout ui-lint ui-test site-check

# The part of `ci` that runs on every OS (the macOS/Windows CI jobs)
ci-portable: lint build test fixtures

# End-to-end migration in clean Ubuntu containers (needs docker).
# `just e2e --archive FILE` imports an existing archive instead of a seeded one.
# `just e2e --lan [--only A|B1|B2|B3|C]... [--ubuntu-rmem]`: two containers on a
# Docker network migrate over LAN (pairing, interruption + resume, rollback).
# `just e2e --link`: two containers pair and send a file over a link (clipboard and
# Handoff are covered by in-process tests; see tests/e2e/link.sh).
# `just e2e --screen`: two containers pair; one views the other's fake screen over
# the link, the sharer's CLI stops it, then `screen=off` refuses (see tests/e2e/screen.sh).
# `just e2e --cross-os`: restore onto fake Windows/macOS layouts (see tests/e2e/README.md).
e2e *args:
    tests/e2e/run.sh {{args}}

# Log machine load (loadavg, MemAvailable, free disk) every 30 s to /tmp/carrova-load.log
load-watch:
    while true; do printf '%s load=%s mem_mib=%s disk_mib=%s\n' "$(date +%T)" "$(cut -d' ' -f1-3 /proc/loadavg)" "$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)" "$(df -BM --output=avail . | tail -1 | tr -dc 0-9)" >> /tmp/carrova-load.log; sleep 30; done

# --- Desktop (Phase 4) ---

# Install front-end deps exactly as locked
ui-install:
    pnpm install --frozen-lockfile

# Run the desktop app with hot reload (Vite + tauri dev)
ui-dev:
    pnpm --filter desktop tauri dev

# Front-end lint: eslint + prettier --check + type check
ui-lint:
    pnpm --filter desktop exec eslint . --max-warnings 0
    pnpm --filter desktop exec prettier --check .
    pnpm --filter desktop exec tsc -b
    pnpm --filter desktop-e2e-app typecheck

# Front-end unit tests (Vitest, jsdom)
ui-test:
    pnpm --filter desktop exec vitest run

# Website (apps/site): lint + type check + unit tests (its own CI: pages.yml)
site-check:
    pnpm --filter site exec eslint . --max-warnings 0
    pnpm --filter site exec prettier --check .
    pnpm --filter site exec tsc -b
    pnpm --filter site exec vitest run

# Website: live dev server, and the static build GitHub Pages serves
site-dev:
    pnpm --filter site dev

site-build:
    pnpm --filter site build

# Recapture the site's product shots from the desktop gallery (light + dark WebP)
site-shots:
    pnpm --filter site shots

# Tauri CLI passthrough (CI's tauri-action calls `just tauri build`)
tauri *args:
    pnpm --filter desktop tauri {{args}}

# Release packages (AppImage + .deb) with the signed recipe bundle embedded.
# Local release keys by default; CI passes TAURI_SIGNING_* and its own signer.
package version="1" bundles="appimage,deb":
    just bundle {{version}}
    just bundle-sign
    just bundle-verify
    CARROVA_SHIPPED_INDEX_HASH="$(cargo xtask bundle pin --dir dist/recipes)" TAURI_SIGNING_PRIVATE_KEY="${TAURI_SIGNING_PRIVATE_KEY:-$(cat ~/.config/carrova-release/updater.key)}" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-$(cat ~/.config/carrova-release/updater.key.password)}" just tauri build --bundles {{bundles}} --config src-tauri/tauri.release.conf.json

# Alias kept for muscle memory: release packages
desktop-build: package

# Install the Playwright browser (+ system deps on CI)
ui-browsers:
    pnpm --filter desktop exec playwright install --with-deps chromium

# Browser smoke/e2e tests (Playwright) against the production build plus the
# fake port (`--mode e2e`; the shipped `pnpm build` contains no fake)
e2e-ui *args:
    pnpm --filter desktop exec tsc -b
    pnpm --filter desktop exec vite build --mode e2e --outDir dist-e2e --emptyOutDir
    pnpm --filter desktop exec playwright test {{args}}

# --- Recipe bundle (Phase 4) ---

# Build the recipe bundle from recipes/ into dist/recipes (version N must increase)
bundle version:
    cargo xtask bundle build --recipes recipes --out dist/recipes --version {{version}}

# Sign dist/recipes with a signer key + root-issued cert (defaults: local release keys)
bundle-sign signer="~/.config/carrova-release/bundle-signer.key" cert="~/.config/carrova-release/bundle-signer.cert.json":
    cargo xtask bundle sign --dir dist/recipes --signer {{signer}} --cert {{cert}}

# Verify dist/recipes against the embedded trust roots
bundle-verify:
    cargo xtask bundle verify --dir dist/recipes --roots keys/bundle-roots.json

# --- IPC bindings (Phase 4) ---

# Regenerate TS types for the desktop IPC from Rust (ts-rs)
bindings:
    cargo test -p carrova-view --features ts --test export_bindings -- --ignored

# Re-record the IPC fixtures the UI's fake port replays (real bridge runs)
ipc-fixtures:
    cargo test -p carrova-desktop record_ipc_fixtures -- --ignored
    pnpm --filter desktop exec prettier --write src/ipc/fixtures

# Fail if committed TS bindings are stale
bindings-check:
    #!/usr/bin/env bash
    set -euo pipefail
    tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
    CARROVA_BINDINGS_DIR="$tmp" cargo test -q -p carrova-view --features ts --test export_bindings -- --ignored
    diff -r --exclude=README.md "$tmp" apps/desktop/src/bindings

# Regenerate THIRD_PARTY_NOTICES.md (desktop app's Linux crates + packaging/notices/)
notices:
    cargo xtask notices

# Fail if the committed THIRD_PARTY_NOTICES.md is stale (offline, local registry)
notices-check:
    cargo xtask notices --check

# Fail if release placeholders (OWNER/REPO slug, dev keys) remain
release-preflight:
    bash .github/scripts/release-preflight.sh

# Real desktop app smoke (tauri-driver + WebdriverIO under xvfb)
e2e-app *args:
    apps/desktop/e2e-app/run.sh {{args}}

# Recipe bundle update e2e (local release host, test root)
e2e-bundle *args:
    tests/e2e/bundle/run.sh {{args}}

# Tests live in tests/<module>/, never under src/
test-layout:
    scripts/check-test-layout.sh

# --- Commit conventions ---

# Lint commit messages in a range (default: commits on this branch not on main)
commitlint from="origin/main" to="HEAD":
    pnpm exec commitlint --from {{from}} --to {{to}} --verbose

# Lint one message (e.g. a PR title) read from stdin
commitlint-msg:
    pnpm exec commitlint --verbose

# Opt in to the local commit-msg hook (lints every commit before it is created)
hooks:
    git config core.hooksPath .githooks
