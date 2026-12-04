//! Signed downloads (docs/security.md): a game or launcher archive is installed only when its
//! SHA-256 matches the release's SHA256SUMS and that list is signed by one of the keys built in
//! from crates/horizon-release-sign/release-keys.txt. A release from before signing installs only
//! with the SHA-256 pinned for it in legacy-releases.txt (a rollback). Anything else is refused
//! with a message saying why.

use crate::backend::REPO;
use horizon_release_sign::{PublicKey, SIGNATURE, SIGNATURE_V2, SUMS};

/// Where a release's attached file downloads from (GitHub's fixed address for it).
pub fn asset_url(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{name}")
}

/// The signed SHA-256 of `asset` in release `tag` from `repository`, fetching its SHA256SUMS and
/// SHA256SUMS.sig with `fetch` (None: the release has no such file), or why the download must be
/// refused. A release from before signing gets its pinned SHA-256 — but only where the pins belong
/// to `repository` (upstream's history is not a fork's), whatever files it carries now.
pub fn digest(
    repository: &str,
    tag: &str,
    asset: &str,
    keys: &[PublicKey],
    fetch: impl Fn(&str) -> Result<Option<Vec<u8>>, String>,
) -> Result<String, String> {
    if let Some(hex) = horizon_release_sign::legacy_digest_for(repository, tag, asset) {
        return Ok(hex.to_owned());
    }
    let sums = fetch(&asset_url(tag, SUMS))?;
    let signature = fetch(&asset_url(tag, SIGNATURE))?
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    horizon_release_sign::signed_digest(tag, asset, sums.as_deref(), signature.as_deref(), keys)
}

/// The signed SHA-256 of `asset` in the Nightly published under `tag` (`nightly`, or a dated
/// `nightly-<date>`) that installs as `version` (`nightly-<date>-<commit>`, parsed strictly from its
/// title by `horizon_release_sign::nightly_title_version`): its SHA256SUMS.v2.sig must sign the
/// checksums for exactly that version, so an older Nightly can't be served as a newer one. The
/// channel's SHA256SUMS.sig is for launchers from before and is not read.
pub fn nightly_digest(
    tag: &str,
    version: &str,
    asset: &str,
    keys: &[PublicKey],
    fetch: impl Fn(&str) -> Result<Option<Vec<u8>>, String>,
) -> Result<String, String> {
    let sums = fetch(&asset_url(tag, SUMS))?;
    let signature = fetch(&asset_url(tag, SIGNATURE_V2))?
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    horizon_release_sign::nightly_digest(
        version,
        asset,
        sums.as_deref(),
        signature.as_deref(),
        keys,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_release_sign::{sha256_hex, sums_file, SigningKey};

    #[test]
    fn the_launcher_ships_with_a_release_key() {
        // With no key for this launcher's repository in release-keys.txt every release after the
        // pinned ones would be refused: this fails until the release environment's public key is
        // listed under the repository's own section (docs/security.md).
        assert!(
            !horizon_release_sign::trusted_keys_for(REPO).is_empty(),
            "crates/horizon-release-sign/release-keys.txt lists no key for {REPO}"
        );
    }

    /// Release assets and their signed checksums download from the fork this launcher is built for,
    /// which owns its own signing key, never from the upstream repository.
    #[test]
    fn release_assets_are_read_from_the_fork() {
        assert_eq!(
            asset_url("nightly", SUMS),
            "https://github.com/Vaelmir/Horizon-Offline/releases/download/nightly/SHA256SUMS"
        );
        assert_eq!(REPO, "Vaelmir/Horizon-Offline");
        let url = asset_url("v2026.10.19", SIGNATURE);
        assert!(url.starts_with("https://github.com/Vaelmir/Horizon-Offline/releases/download/"));
        assert!(
            !url.starts_with("https://github.com/horizon-rust/horizon/"),
            "an asset must not be read from the upstream repository: {url}"
        );
    }

    #[test]
    fn releases_from_before_signing_install_only_with_their_pinned_files() {
        let tampered =
            |_: &str| -> Result<Option<Vec<u8>>, String> { Ok(Some(b"anything".to_vec())) };
        let unsigned = |_: &str| -> Result<Option<Vec<u8>>, String> { Ok(None) };
        let pinned =
            horizon_release_sign::legacy_digest("v2026.10.12", "horizon-linux-x86_64.tar.gz")
                .expect("v2026.10.12 is from before signing");
        // Upstream owns the pins: its pre-signing releases still install from them, with no keys.
        assert_eq!(
            digest(
                "horizon-rust/horizon",
                "v2026.10.12",
                "horizon-linux-x86_64.tar.gz",
                &[],
                tampered
            ),
            Ok(pinned.to_owned())
        );
        // The fork and any unknown repository inherit nothing: the same tag is checked like any
        // other release, so unsigned serving is refused and garbage files fail verification.
        for repository in ["Vaelmir/Horizon-Offline", "someone/else"] {
            let refused = digest(
                repository,
                "v2026.10.12",
                "horizon-linux-x86_64.tar.gz",
                &[],
                unsigned,
            )
            .unwrap_err();
            assert!(refused.contains("not signed"), "{repository}: {refused}");
            assert!(digest(
                repository,
                "v2026.10.12",
                "horizon-linux-x86_64.tar.gz",
                &[],
                tampered
            )
            .is_err());
        }
    }

    #[test]
    fn only_archives_signed_by_a_built_in_key_install() {
        let (key, _) = SigningKey::generate().unwrap();
        let sums = sums_file(&[("horizon.zip".into(), sha256_hex(b"game"))]);
        let signature = key.sign("v2099.01.01", sums.as_bytes());
        // GitHub as it answers for a signed release (any tag: the files are what a replay would serve).
        let signed = |url: &str| -> Result<Option<Vec<u8>>, String> {
            assert!(
                url.starts_with("https://github.com/Vaelmir/Horizon-Offline/releases/download/")
            );
            Ok(Some(
                if url.ends_with(".sig") {
                    signature.clone()
                } else {
                    sums.clone()
                }
                .into_bytes(),
            ))
        };
        let keys = [key.public()];
        assert_eq!(
            digest(
                "Vaelmir/Horizon-Offline",
                "v2099.01.01",
                "horizon.zip",
                &keys,
                signed
            ),
            Ok(sha256_hex(b"game"))
        );
        // Signed for another tag, by another key, or not listing the archive: refused.
        assert!(digest(
            "Vaelmir/Horizon-Offline",
            "v2099.01.02",
            "horizon.zip",
            &keys,
            signed
        )
        .is_err());
        let (other, _) = SigningKey::generate().unwrap();
        assert!(digest(
            "Vaelmir/Horizon-Offline",
            "v2099.01.01",
            "horizon.zip",
            &[other.public()],
            signed
        )
        .is_err());
        assert!(digest(
            "Vaelmir/Horizon-Offline",
            "v2099.01.01",
            "other.zip",
            &keys,
            signed
        )
        .is_err());
        // No checksums (a release from before signing): refused, saying so.
        let unsigned = |_: &str| -> Result<Option<Vec<u8>>, String> { Ok(None) };
        let refused = digest(
            "Vaelmir/Horizon-Offline",
            "v2099.01.01",
            "horizon.zip",
            &keys,
            unsigned,
        )
        .unwrap_err();
        assert!(refused.contains("not signed"), "{refused}");
        // Checksums that can't be fetched are an error too, never a pass.
        let offline = |_: &str| -> Result<Option<Vec<u8>>, String> { Err("No connection".into()) };
        assert!(digest(
            "Vaelmir/Horizon-Offline",
            "v2099.01.01",
            "horizon.zip",
            &keys,
            offline
        )
        .is_err());
    }

    /// A fork release is authenticated only by the fork's own key set: a signature by any other
    /// key (upstream's, or another repository's) is refused against the keys the launcher resolves
    /// for the fork, and unsigned serving is refused even where upstream has the tag pinned.
    #[test]
    fn a_foreign_signature_cannot_authenticate_a_fork_release() {
        let fork_keys = horizon_release_sign::trusted_keys_for(REPO);
        assert!(!fork_keys.is_empty(), "the fork lists its own release key");
        let (foreign, _) = SigningKey::generate().unwrap();
        let sums = sums_file(&[("horizon.zip".into(), sha256_hex(b"game"))]);
        let signature = foreign.sign("v2099.01.01", sums.as_bytes());
        let serves = |url: &str| -> Result<Option<Vec<u8>>, String> {
            assert!(
                url.starts_with("https://github.com/Vaelmir/Horizon-Offline/releases/download/")
            );
            Ok(Some(
                if url.ends_with(".sig") {
                    signature.clone()
                } else {
                    sums.clone()
                }
                .into_bytes(),
            ))
        };
        assert!(
            digest(REPO, "v2099.01.01", "horizon.zip", &fork_keys, serves).is_err(),
            "a key the fork doesn't trust must not authenticate a fork release"
        );
        // And an upstream-pinned tag serves the fork nothing: unsigned is refused.
        let unsigned = |_: &str| -> Result<Option<Vec<u8>>, String> { Ok(None) };
        let refused = digest(
            REPO,
            "v2026.10.12",
            "horizon-linux-x86_64.tar.gz",
            &fork_keys,
            unsigned,
        )
        .unwrap_err();
        assert!(refused.contains("not signed"), "{refused}");
    }

    /// The release channel never installs what was signed for a Nightly, whatever tag it is served
    /// under; a Nightly installs only with its own version's signature (SHA256SUMS.v2.sig), never the
    /// channel's, another Nightly's or a release's.
    #[test]
    fn the_release_channel_refuses_nightly_signatures() {
        const VERSION: &str = "nightly-2026-10-28-0c02067";
        let (key, _) = SigningKey::generate().unwrap();
        let keys = [key.public()];
        let sums = sums_file(&[("horizon.zip".into(), sha256_hex(b"game"))]);
        // Serves SHA256SUMS, SHA256SUMS.sig signed for `channel` and SHA256SUMS.v2.sig for `v2`.
        let serving = |channel: &'static str, v2: &'static str| {
            let (one, two) = (
                key.sign(channel, sums.as_bytes()),
                key.sign(v2, sums.as_bytes()),
            );
            let sums = sums.clone();
            move |url: &str| -> Result<Option<Vec<u8>>, String> {
                Ok(Some(
                    if url.ends_with(SIGNATURE_V2) {
                        two.clone()
                    } else if url.ends_with(SIGNATURE) {
                        one.clone()
                    } else {
                        sums.clone()
                    }
                    .into_bytes(),
                ))
            }
        };
        let nightly = serving(horizon_release_sign::NIGHTLY, VERSION);
        assert_eq!(
            nightly_digest("nightly", VERSION, "horizon.zip", &keys, &nightly),
            Ok(sha256_hex(b"game"))
        );
        // Another version than the one signed (an older Nightly served as tonight's, or the reverse).
        assert!(nightly_digest(
            "nightly",
            "nightly-2026-10-29-1111111",
            "horizon.zip",
            &keys,
            &nightly
        )
        .is_err());
        for tag in ["v0.2.81", "nightly", "nightly-2026-10-27"] {
            assert!(
                digest(
                    "Vaelmir/Horizon-Offline",
                    tag,
                    "horizon.zip",
                    &keys,
                    &nightly
                )
                .is_err(),
                "{tag}"
            );
        }
        // Only the channel's signature (a Nightly from before v2): refused by a current launcher.
        let old = |url: &str| -> Result<Option<Vec<u8>>, String> {
            if url.ends_with(SIGNATURE_V2) {
                Ok(None)
            } else {
                nightly(url)
            }
        };
        let refused = nightly_digest("nightly", VERSION, "horizon.zip", &keys, old).unwrap_err();
        assert!(refused.contains("SHA256SUMS.v2.sig"), "{refused}");
        let release = serving("v0.2.81", "v0.2.81");
        assert!(digest(
            "Vaelmir/Horizon-Offline",
            "v0.2.81",
            "horizon.zip",
            &keys,
            &release
        )
        .is_ok());
        assert!(nightly_digest("nightly", VERSION, "horizon.zip", &keys, &release).is_err());
    }
}
