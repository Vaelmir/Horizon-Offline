<p align="center">
  <b>Horizon Offline</b><br>
  An unofficial Horizon-based Minecraft: Java Edition launcher fork focused on
  offline-mode gameplay and portable distribution, with its own build and
  release pipeline.
</p>

<p align="center">
  <sub>NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</sub>
</p>

## Source

- **Repository:** this fork is maintained at `Vaelmir/Horizon-Offline` (branch `main`). Every source
  change is reviewed and validated on that branch before it lands; the release pipeline below builds
  the game from the exact commit it publishes.
- **Upstream baseline:** `horizon-rust/horizon` 0.2.108 (baseline `7954f21`).
- **Minecraft:** Java Edition 26.3 (protocol 777, DataVersion 5023) — pinned in
  `crates/horizon-core/src/version.rs`.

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
- **Independent releases.** The fork compiles its own game client from its own source — no upstream
  game binaries — and publishes signed Windows x64 game releases from this repository (below).

## Unofficial fork status

This repository is **not** the upstream Horizon project and is not maintained by the Horizon Team.
It is a personal/community fork. Upstream attribution and licensing are preserved:

- Upstream project: [horizon-rust/horizon](https://github.com/horizon-rust/horizon)
- Upstream website and docs: [playhorizon.dev](https://playhorizon.dev)

## Supported Minecraft version

- **Minecraft: Java Edition 26.3** (protocol 777, DataVersion 5023), as pinned in
  `crates/horizon-core/src/version.rs`.
- You need **your own copy of Minecraft: Java Edition 26.3**. The launcher ships no Minecraft files;
  it prepares them from the game you own. Where preparation needs the game's own inputs — the client
  jar, libraries, assets, sounds — they stay player-supplied and are never published here.

## Release pipeline (Windows x64)

The fork builds the actual game client (`horizon-official`, shipped as `horizon-client`) from this
repository's source and publishes signed Windows x64 game releases through its own GitHub Releases:

- **Nightly discovery.** The launcher lists game releases from this fork's GitHub Releases endpoint
  (`https://api.github.com/repos/Vaelmir/Horizon-Offline/releases`), selects the Nightly, downloads the
  Windows x64 archive, verifies it, and installs it. The launcher's repository identity, asset URLs and
  signature trust all come from the same constant (`launcher/src/backend.rs`, `REPO`).
- **Integrity.** Every download is checked against a `SHA256SUMS` manifest, Ed25519-signed for the
  exact release tag and the Nightly's dated version. Verification is repository-scoped: a fork release
  is accepted only when signed with the fork's public key
  (`crates/horizon-release-sign/fork-release-keys.txt`), and upstream's key never verifies a fork
  release, nor the reverse. Unknown repositories have no trusted keys and fail closed.
- **Signing key.** The private signing key exists only as the repository's GitHub Actions secret
  `RELEASE_SIGNING_KEY` in the `release` environment. It is never committed, printed or shipped; this
  repository holds the matching public key only.
- **Exporters.** The Java exporters that preparation runs are Horizon's own generated classes,
  committed under `exporters/` (75 classes plus `manifest.json`; there are no Minecraft JARs in the
  bundle). Their manifest key is derived from the committed parity sources,
  `crates/horizon-prepare/src/exporters.rs` and `research-lock.json` alone, and every class file's
  SHA-256 is checked against the manifest (`horizon-prepare check-exporters`). Preparation validates
  the bundle a second time against your own Minecraft inputs before running it, so a stale or tampered
  bundle is regenerated from your copy instead of trusted.
- **Hosted Windows build.** The Windows x64 build runs entirely on GitHub-hosted runners from the
  committed sources and the committed exporter outputs — no self-hosted runner and no Minecraft files
  are needed to build.

**Status:** this pipeline is implemented and validated; the **first signed Nightly has not been
published yet**, so the launcher has no fork release to discover until it is. The repository's older
distribution (`offline-phase4-20261128`) predates this pipeline: it is an unsigned, non-Nightly
archive that the launcher will not select. Only **Windows x64** is claimed here; Linux and macOS
builds are not verified for the fork's pipeline and no such artifacts are published.

## Build prerequisites

- **Rust** — the workspace requires 1.95+; CI pins the exact version in `tools/ci/rust-version`.
  <https://rustup.rs>
- **JDK 25** — needed only to regenerate the Java exporters from your own Minecraft; a plain source
  build validates and reuses the committed `exporters/` bundle, and preparation runs it with a Java
  runtime the launcher manages.
- **Python 3.11+** — only for development tooling and harnesses (not required to build or run the game).
- On Linux: `libasound2-dev libudev-dev` (build dependencies; no Linux release artifacts are claimed).

## Build from source

```sh
# Game client and companions (workspace root) — the release build
cargo build --release --locked \
  -p horizon-official --bin horizon-official \
  -p horizon-client-lib --bin horizon-ctl \
  -p horizon-prepare --bin horizon-prepare \
  -p horizon-server --bin horizon-server
cp target/release/horizon-official target/release/horizon-client   # Windows: horizon-client.exe

# The shared wasm standard library, generated once and placed beside the binaries
cargo run --locked -p cargo-horizon-mod -- wasm-std target/wasm-std/horizon-wasm-std.wasm
cp target/wasm-std/horizon-wasm-std.wasm target/release/

# Launcher (separate workspace)
cargo build --release --manifest-path launcher/Cargo.toml
```

The game client is `target/release/horizon-client(.exe)`; the launcher is
`launcher/target/release/horizon-launcher(.exe)`. See `docs/native-client.md`
("Run from a checkout") and `launcher/README.md` for details.

## Installation and usage

1. Install **Minecraft: Java Edition 26.3** from the official launcher and run it once so the base game
   is present.
2. Run `horizon-launcher(.exe)`. Use **Add offline name** to create a local offline profile, then **Play**.
3. On first play the launcher prepares the version from your own Minecraft install.

Releases: once a signed Windows x64 Nightly is published here, the launcher discovers, verifies and
installs it automatically. Until then, run the fork's own build from a trusted checkout instead
(`horizon-launcher developer-install`; see `launcher/README.md`).

Portable mode: keep `settings.json` / `versions/` next to `horizon-launcher.exe` to store all data beside
the executable instead of in the platform data directory.

## Limitations and known issues

- **Offline accounts cannot use authenticated online-mode multiplayer.** Offline profiles are local
  only; they do not authenticate with Microsoft/Xbox and cannot join online-mode servers that require a
  genuine account. LAN and offline-mode servers are unaffected.
- No Microsoft ownership gate: offline names play without an account (by design in this fork).
- **No signed Nightly has been published yet** — the launcher cannot install a fork release until the
  first one is published to this repository's Releases (see "Release pipeline").
- This is a fork; upstream features and fixes may lag or differ. See upstream
  `docs/known-issues.md` for the upstream baseline's known issues.

## License and third-party notices

- Original Horizon work is released under the **GNU LGPL, version 3 or later** (see `LICENSE`).
  Code merged before the move from MIT stays available under the MIT licence (`LICENSES/MIT.txt`).
- Dependencies keep their own licences; see `THIRD_PARTY_NOTICES.md` and the `LICENSE*` files under
  `third_party/`.
- Minecraft is a trademark of Mojang Synergies AB; its code and assets belong to Mojang and Microsoft
  under the [Minecraft EULA](https://www.minecraft.net/en-us/eula). This fork ships no Mojang files:
  the exporter bundle contains only Horizon's own classes, and Minecraft's jars and assets remain
  player-supplied.

<sub>Horizon is founded by Ludovic Marie and built by the Horizon Team and its contributors. This
unofficial fork is maintained separately and is not endorsed by the Horizon Team.</sub>
