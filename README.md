# Creature Pack

Creature Pack is an offline-first collectible card game built with Rust and Macroquad. Discover original creatures, open five-card boosters, grow your collection, and earn free coins. There are no battles, ads, real-money purchases, or network requirements.

## What is included

- A data-driven starter database of 100 original creatures across three sets, rendered into 300 unique cards; the schema supports adding thousands of cards.
- Seven rarity tiers, three themed boosters, configurable and inspectable rarity odds, one-at-a-time reveals, and opening history.
- Local collection quantities, missing-card views, search, rarity/set filters, completion progress, profile statistics, achievements, daily rewards, and pack missions.
- JSON save/restore support, a responsive touch-first interface, procedural card illustrations, and locally synthesized reveal chimes.
- Rust unit tests for pack generation, rarity odds, duplicate collection handling, coin transactions, save/load, set completion, and daily rewards.

## Run on a desktop

Install Rust 1.80 or newer, then:

```sh
cargo run
cargo test
```

## Build an Android APK

The GitHub Actions workflow builds a debug-signed APK for arm64 Android and uploads it as the `creature-pack-debug-apk` artifact.

To build locally, install the Android SDK, JDK 17, `cargo-apk`, and the Android Rust target:

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk --locked
cargo apk build --lib --target aarch64-linux-android
```

The generated APK is `target/debug/apk/creature-pack.apk`. Install it with:

```sh
adb install -r target/debug/apk/creature-pack.apk
```

After pushing to `main` or `master`, open the repository's **Actions** tab, select the latest **Android APK** run, and download the `creature-pack-debug-apk` artifact. Extract the archive and install `creature-pack.apk` with `adb install -r creature-pack.apk`, or open the APK on the device to install it.

## Save data and backup

The game stores a versioned JSON save in the operating system's per-user data directory. From **Profile**, use **Export backup** to write `creature-pack-backup.json` there, or **Restore backup** to load it. Keep a copy of that file to move progress between devices. The game remains playable offline; daily rewards and pack missions reset on the UTC day.

## Content and balancing

Edit `assets/creatures.csv` to add or change creature records. Set definitions and rarity weights are in `src/content.rs` and `src/booster.rs`. Card art is drawn from each card's element, set and index, so imported illustrations can be added without changing game systems.

Rarity odds per card: Common 55%, Uncommon 25%, Rare 12%, Epic 5%, Legendary 2%, Mythical 0.8%, Secret Rare 0.2%. Pack odds are transparent and each standard pack contains five independent draws. The 300-coin daily gift, three daily +50-coin pack missions, milestones, and starter coins keep the free economy generous.

## Project layout

```text
assets/creatures.csv       bundled, original starter creature data
src/lib.rs                 game models, content, collection, economy, save and tests
src/main.rs                desktop entry point
src/ui.rs                  touch-first Macroquad interface
.github/workflows/         automated Android APK build
```
