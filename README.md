<p align="center">
  <b>Horizon Offline</b><br>
  An unofficial Horizon-based Minecraft: Java Edition launcher fork focused on
  offline-mode gameplay and portable distribution.
</p>

<p align="center">
  <sub>NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</sub>
</p>

## Source

- **Source commit:** `2bcbfe8` (branch `main`) — adds the `mods/` parity-source packaging fix on top of the launcher build commit `c095928472402a30a62a4d46e06dc1157fc273a5`.
- **Upstream baseline:** `horizon-rust/horizon` 0.2.108 (baseline `7954f21`).
- **Minecraft:** Java Edition 26.3 (protocol 777, DataVersion 5023) — verified against `crates/horizon-core/src/version.rs`.
- **Built (UTC):** 2026-11-28T17:04:17Z
- **Toolchain:** rustc 1.100.0, cargo 1.100.0, Temurin JDK 25.0.4.1, target x86_64-pc-windows-msvc

## What this fork is

Horizon Offline is an **unofficial fork** of [Horizon](https://github.com/horizon-rust/horizon)
(a Minecraft: Java Edition client rewritten in Rust). It keeps the upstream client and adds
offline-mode and portable-distribution changes on top:

- **Offline accounts.** Add a local offline name (1–16 letters, digits or `_`) and play without a
  Microsoft account. The offline UUID is the deterministic Minecraft `UUID.nameUUIDFromBytes("OfflinePlayer:<name>")`
  (MD5 name-based v3), so the same name always maps to the same player.
- **Unauthenticated resource preparation.** The preparer can fetch the game's own resources without a
  signed-in owner, so a fresh machine can prepare a version from your own Minecraft install.
- **Portable data directory.** If the launcher executable sits beside a Horizon data folder
  (`settings.json` or `versions/`), that folder is used, so the build stays self-contained and can be
  copied to another drive or machine. Otherwise the launcher falls back to the platform data directory.
- **No size-capped download path for preparation.** The offline preparer uses an uncapped download
  helper so large metadata/resources are not truncated.

## Unofficial fork status

This repository is **not** the upstream Horizon project and is not maintained by the Horizon Team.
It is a personal/community fork. Upstream attribution and licensing are preserved:

- Upstream project: [horizon-rust/horizon](https://github.com/horizon-rust/horizon)
- Upstream website and docs: [playhorizon.dev](https://playhorizon.dev)

## Supported Minecraft version

- **Minecraft: Java Edition 26.3** (protocol 777, DataVersion 5023), as pinned in
  `crates/horizon-core/src/version.rs`.
- You need **your own copy of Minecraft: Java Edition 26.3**. The launcher ships no Minecraft files;
  it prepares them from the game you own.

## Windows x64 distribution

A prebuilt Windows x64 distribution is distributed as a ZIP (for example
`horizon-windows-x64-release-offline-<date>-<time>.zip`). It contains:

- `horizon-launcher.exe` — the launcher.
- `versions/26.3/horizon-client.exe` — the game client.
- `versions/26.3/horizon-prepare.exe` — the resource preparer.

> **Note on release provenance:** the exact source commit a given prebuilt archive was built from is
> not always recorded. Unless a build manifest ties an archive to a specific source revision, treat the
> binary as a preserved known-good distribution whose source-to-binary correspondence is **unverified**.

## Build prerequisites

- **Rust 1.90+** (current stable) — <https://rustup.rs>
- **JDK 25** — required to run the Java exporters during preparation.
- **Python 3.11+** — only for development tooling and harnesses (not required to build or run the game).
- On Linux: `libasound2-dev libudev-dev`.

## Build from source

```sh
# Game client (workspace root)
cargo build --release -p horizon-game -p horizon-client-lib --bins

# Launcher (separate workspace)
cargo build --release --manifest-path launcher/Cargo.toml
```

The game client is `target/release/horizon-client(.exe)`; the launcher is
`launcher/target/release/horizon-launcher(.exe)`. See `docs/native-client.md`
("Run from a checkout") and `launcher/README.md` for details.

## Installation and usage

1. Install **Minecraft: Java Edition 26.3** from the official launcher and run it once so the base game
   is present.
2. Extract the Windows x64 distribution ZIP to a folder.
3. Run `horizon-launcher.exe`. Use **Add offline name** to create a local offline profile, then **Play**.
4. On first play the launcher prepares the version from your own Minecraft install (this needs the JDK).

Portable mode: keep `settings.json` / `versions/` next to `horizon-launcher.exe` to store all data beside
the executable instead of in the platform data directory.

## Limitations and known issues

- **Offline accounts cannot use authenticated online-mode multiplayer.** Offline profiles are local
  only; they do not authenticate with Microsoft/Xbox and cannot join online-mode servers that require a
  genuine account. LAN and offline-mode servers are unaffected.
- No Microsoft ownership gate: offline names play without an account (by design in this fork).
- This is a fork; upstream features and fixes may lag or differ. See upstream
  `docs/known-issues.md` for the upstream baseline's known issues.
- Prebuilt archives may contain a local offline profile/settings from the machine that built them;
  review a distribution before sharing it.

## License and third-party notices

- Original Horizon work is released under the **GNU LGPL, version 3 or later** (see `LICENSE`).
  Code merged before the move from MIT stays available under the MIT licence (`LICENSES/MIT.txt`).
- Dependencies keep their own licences; see `THIRD_PARTY_NOTICES.md` and the `LICENSE*` files under
  `third_party/`.
- Minecraft is a trademark of Mojang Synergies AB; its code and assets belong to Mojang and Microsoft
  under the [Minecraft EULA](https://www.minecraft.net/en-us/eula). This fork ships no Mojang files.

<sub>Horizon is founded by Ludovic Marie and built by the Horizon Team and its contributors. This
unofficial fork is maintained separately and is not endorsed by the Horizon Team.</sub>