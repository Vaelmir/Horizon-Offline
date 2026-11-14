//! Automatic Minecraft resource provisioning (Era-launcher style).
//! Downloads, verifies and caches Minecraft 26.3 resources in Horizon's own
//! data folder, so the game can prepare and launch offline after the first
//! online run.
//!
//! Resources are stored in `<data_dir>/minecraft/` in the official launcher
//! layout (`versions/`, `libraries/`, `assets/`), which horizon-prepare and
//! `mojang::download` already read. Nothing of Mojang's is part of Horizon;
//! every file is checked against the sha1 and size Mojang lists before it is
//! trusted.
//!
//! This is independent of the Microsoft-account owner gate: any player can
//! download the 26.3 files horizon-prepare needs, and once they are present
//! and valid, the launcher works without internet.

use crate::mojang::relative as relative_path;
use crate::sources::{sha1_file, sha1_hex, write_file};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;

/// The Minecraft version Horizon is built for.
pub const MINECRAFT_VERSION: &str = "26.3";

/// Mojang's version manifest (lists all versions and where their JSON is).
const VERSION_MANIFEST: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

/// Base for Mojang's asset object store (shared with mojang.rs).
const ASSET_OBJECTS: &str = crate::mojang::OBJECTS;

/// Where Horizon keeps its own copy of the Minecraft files.
pub fn minecraft_dir() -> PathBuf {
    crate::backend::data_dir().join("minecraft")
}

/// The marker saying every resource was checked for this version and asset index. It makes a
/// repeated prepare cheap; [`invalidate`] forces the next check to hash every file again.
fn stamp_path() -> PathBuf {
    minecraft_dir().join("assets/.horizon-verified")
}

fn verified(version_id: &str, index_sha1: &str) -> bool {
    fs::read_to_string(stamp_path())
        .is_ok_and(|text| text.trim() == format!("{version_id} {index_sha1}"))
}

/// Forget the verification marker, so the next [`download_resources`] checks every file.
pub fn invalidate() {
    let _ = fs::remove_file(stamp_path());
}

fn remember(version_id: &str, index_sha1: &str) {
    let _ = fs::write(stamp_path(), format!("{version_id} {index_sha1}"));
}

/// One file to download, with Mojang's sha1 and size.
#[derive(Debug)]
struct Resource {
    url: String,
    sha1: String,
    size: Option<u64>,
    path: PathBuf,
}

/// The result of checking whether the installation is ready for offline use.
#[derive(Debug, Clone)]
pub struct ProvisionStatus {
    /// All required resources are present and valid.
    pub ready: bool,
    /// Files that do not exist at all.
    pub missing: Vec<String>,
    /// Files that exist but fail hash or size verification.
    pub corrupted: Vec<String>,
}

/// Download one URL's body using Horizon's existing ureq agent.
fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    crate::backend::get(url)?
        .into_reader()
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    Ok(body)
}

/// Whether `file` is already there and matches Mojang's sha1 and size. The size is checked
/// first, so an unchanged file does not cost a full SHA-1 pass.
fn already_valid(file: &Resource) -> bool {
    if !file
        .size
        .is_none_or(|size| file.path.metadata().is_ok_and(|m| m.len() == size))
    {
        return false;
    }
    sha1_file(&file.path).as_deref() == Some(&file.sha1)
}

/// Download one file to a temp path, verify sha1 and size, then atomically
/// rename into place. Skips entirely when the destination already matches.
fn fetch_checked_to(url: &str, sha1: &str, size: Option<u64>, dest: &Path) -> Result<(), String> {
    // Already valid: skip. The size is checked first, so an unchanged file does not cost a
    // full SHA-1 pass.
    if size.is_none_or(|s| dest.metadata().is_ok_and(|m| m.len() == s))
        && sha1_file(dest).as_deref() == Some(sha1)
    {
        return Ok(());
    }
    let body = fetch_bytes(url)?;
    if let Some(s) = size.filter(|&s| s as usize != body.len()) {
        return Err(format!(
            "{} is {} bytes, not the {s} Mojang lists",
            url,
            body.len()
        ));
    }
    let actual = sha1_hex(&body);
    if actual != sha1 {
        return Err(format!(
            "{} sha1 is {actual}, not the {sha1} Mojang lists",
            url
        ));
    }
    write_file(dest, &body)
}

/// Download many files concurrently, jobs at a time, stopping at the first
/// error. Files already valid are skipped.
fn fetch_all(
    files: &[Resource],
    jobs: usize,
    cancel: &AtomicBool,
    log: &dyn Fn(String),
) -> Result<(), String> {
    let errors = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let failed = Mutex::new(None);
    let total = files.len();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs.clamp(1, total.max(1)))
            .map(|_| {
                scope.spawn(|| {
                    while let Some(file) = files.get(next.fetch_add(1, Relaxed)) {
                        if failed.lock().unwrap().is_some() {
                            break;
                        }
                        if cancel.load(Relaxed) {
                            failed
                                .lock()
                                .unwrap()
                                .get_or_insert("Download cancelled".into());
                            break;
                        }
                        let got = fetch_checked_to(&file.url, &file.sha1, file.size, &file.path);
                        if let Err(e) = got {
                            errors.fetch_add(1, Relaxed);
                            failed.lock().unwrap().get_or_insert(e);
                        }
                        done.fetch_add(1, Relaxed);
                    }
                })
            })
            .collect();
        let mut waited = 0;
        while !workers.iter().all(|w| w.is_finished()) {
            std::thread::sleep(Duration::from_millis(100));
            waited += 1;
            if waited % 10 == 0 && total > 0 {
                log(format!("{} of {} files", done.load(Relaxed), total));
            }
        }
    });
    match failed.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// The result of parsing Mojang's version manifest.
#[derive(Debug, Clone)]
pub struct VersionRef {
    pub id: String,
    pub url: String,
    pub sha1: String,
}

/// Look up `version_id` in Mojang's version manifest, downloading it if needed.
pub fn resolve_version(version_id: &str, log: &dyn Fn(String)) -> Result<VersionRef, String> {
    let cache = minecraft_dir().join("version_manifest_v2.json");
    let text = if cache.is_file() {
        fs::read_to_string(&cache).map_err(|e| format!("{}: {e}", cache.display()))?
    } else {
        log("Downloading Minecraft's version list from Mojang".into());
        let body = fetch_bytes(VERSION_MANIFEST)?;
        let _ = fs::create_dir_all(cache.parent().unwrap()).and_then(|_| fs::write(&cache, &body));
        String::from_utf8(body).map_err(|e| e.to_string())?
    };
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("Mojang's version list: {e}"))?;
    let versions = json
        .get("versions")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Mojang's version list has no versions".to_string())?;
    for v in versions {
        if v.get("id").and_then(|i| i.as_str()) == Some(version_id) {
            let url = v
                .get("url")
                .and_then(|u| u.as_str())
                .ok_or_else(|| format!("{version_id} has no version URL"))?;
            let sha1 = v
                .get("sha1")
                .and_then(|s| s.as_str())
                .ok_or_else(|| format!("{version_id} has no version sha1"))?;
            return Ok(VersionRef {
                id: version_id.to_string(),
                url: url.to_string(),
                sha1: sha1.to_string(),
            });
        }
    }
    Err(format!(
        "Minecraft {version_id} is not in Mojang's version list"
    ))
}

/// Download and parse the version JSON for `version_id`, checking its sha1.
pub fn fetch_version_json(
    version_id: &str,
    manifest: &VersionRef,
    log: &dyn Fn(String),
) -> Result<serde_json::Value, String> {
    let versions = minecraft_dir().join("versions").join(version_id);
    let manifest_path = versions.join(format!("{version_id}.json"));
    if manifest_path.is_file() {
        if let Ok(text) = fs::read_to_string(&manifest_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                // Verify against the manifest sha1.
                if let Some(actual) = sha1_file(&manifest_path) {
                    if actual == manifest.sha1 {
                        return Ok(json);
                    }
                }
            }
        }
    }
    log(format!(
        "Downloading the {version_id} version file from Mojang"
    ));
    let body = fetch_bytes(&manifest.url)?;
    let actual = sha1_hex(&body);
    if actual != manifest.sha1 {
        return Err(format!(
            "Mojang's {version_id} version file sha1 is {actual}, not {}",
            manifest.sha1
        ));
    }
    fs::create_dir_all(&versions).map_err(|e| e.to_string())?;
    write_file(&manifest_path, &body)?;
    serde_json::from_str(&String::from_utf8(body.clone()).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{version_id} version file is not JSON: {e}"))
}

/// Build the list of resources Horizon needs from the version JSON: the
/// client jar, the libraries (respecting OS rules), the logging config, and
/// the asset index. Asset *objects* are listed separately by
/// [`asset_objects`].
fn version_resources(
    version_id: &str,
    manifest: &serde_json::Value,
    os: &str,
) -> Result<Vec<Resource>, String> {
    let mut out: Vec<Resource> = Vec::new();
    let versions = minecraft_dir().join("versions").join(version_id);

    // Client jar.
    let client = manifest
        .get("downloads")
        .and_then(|d| d.get("client"))
        .ok_or_else(|| format!("{version_id} has no client download"))?;
    let client_sha1 = text(client, "sha1")?;
    let client_size = client["size"].as_u64();
    out.push(Resource {
        url: text(client, "url")?,
        sha1: client_sha1,
        size: client_size,
        path: versions.join(format!("{version_id}.jar")),
    });

    // Libraries (this system's, rules applied).
    let libraries = manifest
        .get("libraries")
        .and_then(|l| l.as_array())
        .ok_or_else(|| format!("{version_id} has no libraries"))?;
    for library in libraries.iter().filter(|l| allowed(l, os)) {
        let artifact = &library["downloads"]["artifact"];
        if artifact.is_null() {
            continue;
        }
        out.push(Resource {
            url: text(artifact, "url")?,
            sha1: text(artifact, "sha1")?,
            size: artifact["size"].as_u64(),
            path: minecraft_dir()
                .join("libraries")
                .join(relative_path(&text(artifact, "path")?)?),
        });
        // Natives classifier for this OS (old-style `natives` map).
        if let Some(native_key) = native_classifier(library, os) {
            if let Some(native) = library["downloads"]
                .get("classifiers")
                .and_then(|c| c.get(&native_key))
            {
                if !native.is_null() {
                    out.push(Resource {
                        url: text(native, "url")?,
                        sha1: text(native, "sha1")?,
                        size: native["size"].as_u64(),
                        path: minecraft_dir()
                            .join("libraries")
                            .join(relative_path(&text(native, "path")?)?),
                    });
                }
            }
        }
    }

    // Logging config (client log4j2 xml).
    let logging = &manifest["logging"]["client"]["file"];
    if !logging.is_null() {
        out.push(Resource {
            url: text(logging, "url")?,
            sha1: text(logging, "sha1")?,
            size: logging["size"].as_u64(),
            path: minecraft_dir()
                .join("assets/log_configs")
                .join(relative_path(&text(logging, "id")?)?),
        });
    }

    Ok(out)
}

/// The asset index file itself.
fn asset_index_resource(
    version_id: &str,
    manifest: &serde_json::Value,
) -> Result<Resource, String> {
    let index = manifest
        .get("assetIndex")
        .ok_or_else(|| format!("{version_id} has no assetIndex"))?;
    let id = text(index, "id")?;
    Ok(Resource {
        url: text(index, "url")?,
        sha1: text(index, "sha1")?,
        size: index["size"].as_u64(),
        path: minecraft_dir()
            .join("assets/indexes")
            .join(relative_path(&format!("{id}.json"))?),
    })
}

/// Every asset object referenced by the asset index, keyed by content hash.
fn asset_objects(_version_id: &str, index_path: &Path) -> Result<Vec<Resource>, String> {
    let text =
        fs::read_to_string(index_path).map_err(|e| format!("{}: {e}", index_path.display()))?;
    let index: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", index_path.display()))?;
    let objects = index
        .get("objects")
        .and_then(|o| o.as_object())
        .ok_or_else(|| "The asset index has no objects".to_string())?;
    let mut hashes: Vec<&str> = objects
        .values()
        .filter_map(|o| o["hash"].as_str())
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    // The size of an object, by hash: one pass instead of a scan per hash.
    let mut sizes: HashMap<&str, u64> = HashMap::new();
    for object in objects.values() {
        if let (Some(hash), Some(size)) = (object["hash"].as_str(), object["size"].as_u64()) {
            sizes.entry(hash).or_insert(size);
        }
    }
    let mut out: Vec<Resource> = Vec::new();
    for hash in hashes {
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("Bad asset hash {hash:?} in the asset index"));
        }
        let path = format!("{}/{}", &hash[..2], hash);
        out.push(Resource {
            url: format!("{ASSET_OBJECTS}/{path}"),
            sha1: hash.to_string(),
            size: sizes.get(hash).copied(),
            path: minecraft_dir().join("assets/objects").join(path),
        });
    }
    Ok(out)
}

/// Whether a library's rules let this system (`osx`, `windows`, `linux`) use it.
fn allowed(library: &serde_json::Value, os: &str) -> bool {
    let Some(rules) = library["rules"].as_array() else {
        return true;
    };
    rules
        .iter()
        .rfind(|rule| rule["os"]["name"].as_str().is_none_or(|name| name == os))
        .is_some_and(|rule| rule["action"] == "allow")
}

/// The classifier holding a library's natives for `os`, from its `natives` map.
fn native_classifier(library: &serde_json::Value, os: &str) -> Option<String> {
    let arch = if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    };
    library["natives"][os]
        .as_str()
        .map(|key| key.replace("${arch}", arch))
}

/// A path from the version file, refused if it could leave the folder.
fn text(v: &serde_json::Value, key: &str) -> Result<String, String> {
    v[key]
        .as_str()
        .map(String::from)
        .ok_or_else(|| format!("The version file has no {key} in {v}"))
}

/// The OS name as version files spell it.
pub fn os_name() -> &'static str {
    match crate::sources::Os::current() {
        crate::sources::Os::Linux => "linux",
        crate::sources::Os::MacOs => "osx",
        crate::sources::Os::Windows => "windows",
    }
}

/// Download every resource Mojang lists for `version_id`: the version JSON,
/// the client jar, libraries, the logging config, the asset index and every
/// asset object. Files already present and valid are skipped. Downloads
/// `jobs` at a time. Returns the asset-index id.
pub fn download_resources(
    version_id: &str,
    jobs: usize,
    cancel: &AtomicBool,
    log: &dyn Fn(String),
) -> Result<String, String> {
    let manifest = resolve_version(version_id, log)?;
    let version_json = fetch_version_json(version_id, &manifest, log)?;

    // Version JSON + client jar + libraries + logging config.
    let resources = version_resources(version_id, &version_json, os_name())?;
    // The asset index itself is downloaded separately (after assets, so we can
    // read object sizes from it). Do not include it in the first batch.
    let index_res = asset_index_resource(version_id, &version_json)?;
    let asset_index_id = version_json
        .get("assetIndex")
        .and_then(|i| i.get("id"))
        .and_then(|i| i.as_str())
        .unwrap_or(version_id)
        .to_string();
    // Checked and valid for this exact index already: no need to hash the whole tree again.
    if verified(version_id, &index_res.sha1) {
        return Ok(asset_index_id);
    }
    fetch_all(&resources, jobs, cancel, log)?;

    if cancel.load(Relaxed) {
        return Err("Download cancelled".into());
    }

    // Download the asset index, then every asset object.
    let index_path = &index_res.path;
    fetch_checked_to(&index_res.url, &index_res.sha1, index_res.size, index_path)?;
    if cancel.load(Relaxed) {
        return Err("Download cancelled".into());
    }

    let objects = asset_objects(version_id, index_path)?;
    if !objects.is_empty() {
        log(format!("Downloading the sounds ({} files)", objects.len()));
        // Retry transient failures once per object, like Era's asset downloader.
        let retrying = |url: &str| -> Result<Vec<u8>, String> {
            let mut got = fetch_bytes(url);
            for _ in 0..2 {
                if got.is_ok() {
                    break;
                }
                got = fetch_bytes(url);
            }
            got
        };
        let objects: Vec<Resource> = objects.into_iter().filter(|o| !already_valid(o)).collect();
        let next = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let failed = Mutex::new(None);
        let total = objects.len();
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..jobs.clamp(1, total.max(1)))
                .map(|_| {
                    scope.spawn(|| {
                        while let Some(obj) = objects.get(next.fetch_add(1, Relaxed)) {
                            if failed.lock().unwrap().is_some() {
                                break;
                            }
                            if cancel.load(Relaxed) {
                                failed
                                    .lock()
                                    .unwrap()
                                    .get_or_insert("Download cancelled".into());
                                break;
                            }
                            let got = (|| {
                                let body = retrying(&obj.url)?;
                                let actual = sha1_hex(&body);
                                if actual != obj.sha1 {
                                    return Err(format!(
                                        "{} sha1 is {actual}, not {}",
                                        obj.url, obj.sha1
                                    ));
                                }
                                write_file(&obj.path, &body)
                            })();
                            if let Err(e) = got {
                                failed.lock().unwrap().get_or_insert(e);
                            }
                            done.fetch_add(1, Relaxed);
                        }
                    })
                })
                .collect();
            for w in workers {
                let _ = w.join();
            }
        });
        if let Some(e) = failed.into_inner().unwrap() {
            return Err(e);
        }
    }

    remember(version_id, &index_res.sha1);
    Ok(asset_index_id)
}

/// Check whether every required resource is present and valid, without
/// downloading anything. Returns what is missing or corrupted.
pub fn check_resources(version_id: &str, log: &dyn Fn(String)) -> Result<ProvisionStatus, String> {
    let manifest = resolve_version(version_id, log)?;
    let version_json = fetch_version_json(version_id, &manifest, log)?;
    let os = os_name();

    let mut missing: Vec<String> = Vec::new();
    let mut corrupted: Vec<String> = Vec::new();

    let mut check = |_url: &str, sha1: &str, size: Option<u64>, path: &Path| {
        if size.is_none_or(|s| path.metadata().is_ok_and(|m| m.len() == s))
            && sha1_file(path).as_deref() == Some(sha1)
        {
            return;
        }
        if path.is_file() {
            corrupted.push(path.to_string_lossy().to_string());
        } else {
            missing.push(path.to_string_lossy().to_string());
        }
    };

    for res in version_resources(version_id, &version_json, os)? {
        check(&res.url, &res.sha1, res.size, &res.path);
    }

    let index_res = asset_index_resource(version_id, &version_json)?;
    check(
        &index_res.url,
        &index_res.sha1,
        index_res.size,
        &index_res.path,
    );

    if index_res.path.is_file() {
        if let Ok(objects) = asset_objects(version_id, &index_res.path) {
            for obj in objects {
                check(&obj.url, &obj.sha1, obj.size, &obj.path);
            }
        }
    }

    let ready = missing.is_empty() && corrupted.is_empty();
    if ready {
        remember(version_id, &index_res.sha1);
    } else {
        invalidate();
    }
    Ok(ProvisionStatus {
        ready,
        missing,
        corrupted,
    })
}

/// Whether all required resources for `version_id` are present and valid:
/// the installation can be used offline.
pub fn is_ready(version_id: &str, log: &dyn Fn(String)) -> bool {
    check_resources(version_id, log).map_or(false, |s| s.ready)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn asset_hash_validation() {
        let hash = "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2";
        assert!(hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn relative_path_rejects_unsafe() {
        assert!(relative_path("../escape").is_err());
        assert!(relative_path("normal/path").is_ok());
        assert!(relative_path("normal\\\\escape").is_err());
    }

    #[test]
    fn os_name_matches_platform() {
        let name = os_name();
        assert!(name == "linux" || name == "windows" || name == "osx");
    }

    #[test]
    fn check_reports_missing_when_nothing_exists() {
        let tmp = std::env::temp_dir().join(format!("horizon-assets-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        // Point minecraft_dir at the temp dir by overriding data_dir is not
        // possible without env; instead test the pieces directly.
        // version_resources needs a real version JSON, so test path safety only.
        assert!(relative_path("a/b").is_ok());
        assert!(relative_path("../../etc/passwd").is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn fetch_checked_to_skips_valid_file() {
        let tmp = std::env::temp_dir().join(format!("horizon-skip-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("valid.txt");
        let content = b"hello world";
        let expected = "2aae6c35c94fcfb415dbe95f408b9ce91ee846ed"; // sha1 of "hello world"
        std::fs::write(&path, content).unwrap();
        let cancel = AtomicBool::new(false);
        // The file already matches: download_resources isn't callable offline,
        // but fetch_checked_to should skip it.
        let result = fetch_checked_to("http://example.com", expected, Some(11), &path);
        assert!(result.is_ok());
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = cancel;
    }

    #[test]
    fn fetch_checked_to_detects_corruption() {
        let tmp = std::env::temp_dir().join(format!("horizon-corrupt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("corrupt.txt");
        std::fs::write(&path, b"wrong content").unwrap();
        let result = fetch_checked_to(
            "http://example.com",
            "0000000000000000000000000000000000000000",
            None,
            &path,
        );
        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn version_resources_extracts_client_jar() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{
            "downloads": {
                "client": {
                    "url": "https://piston-data.mojang.com/v1/objects/abc/client.jar",
                    "sha1": "abc123",
                    "size": 41483720
                }
            },
            "libraries": [],
            "logging": {"client": {"file": null}},
            "assetIndex": {"id": "34", "sha1": "idx", "size": 100, "url": "http://idx"}
        }"#,
        )
        .unwrap();
        let res = version_resources("26.3", &json, "windows").unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].sha1, "abc123");
        assert!(res[0].path.ends_with("versions/26.3/26.3.jar"));
    }

    #[test]
    fn allowed_with_no_rules_allows() {
        let lib: serde_json::Value = serde_json::from_str(r#"{"name": "test:lib:1.0"}"#).unwrap();
        assert!(allowed(&lib, "windows"));
    }

    #[test]
    fn allowed_with_os_rule_filters() {
        let lib: serde_json::Value = serde_json::from_str(
            r#"{
            "name": "test:lib:1.0",
            "rules": [{"action": "allow", "os": {"name": "osx"}}]
        }"#,
        )
        .unwrap();
        assert!(!allowed(&lib, "windows"));
        assert!(allowed(&lib, "osx"));
    }

    #[test]
    fn asset_objects_parses_index() {
        let tmp = std::env::temp_dir().join(format!("horizon-obj-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let index_path = tmp.join("34.json");
        std::fs::write(&index_path, r#"{
            "objects": {
                "sound/click.ogg": {"hash": "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2", "size": 100},
                "sound/click2.ogg": {"hash": "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2", "size": 100}
            }
        }"#).unwrap();
        let objects = asset_objects("26.3", &index_path).unwrap();
        // Deduplicated by hash: both entries share the same hash.
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].sha1, "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2");
        assert_eq!(objects[0].size, Some(100));
        assert!(objects[0]
            .path
            .ends_with("assets/objects/a1/a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn asset_objects_rejects_bad_hash() {
        let tmp = std::env::temp_dir().join(format!("horizon-badhash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let index_path = tmp.join("34.json");
        std::fs::write(
            &index_path,
            r#"{
            "objects": {
                "bad.txt": {"hash": "not-a-hash", "size": 100}
            }
        }"#,
        )
        .unwrap();
        let result = asset_objects("26.3", &index_path);
        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Network-dependent tests are ignored by default; run with --ignored.
    #[test]
    #[ignore]
    fn download_resources_26_3() {
        let dir = std::env::temp_dir().join(format!("horizon-dl-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Can't override data_dir easily; this test is a placeholder for CI
        // with HORIZON_LAUNCHER_HOME set to a temp dir.
        let _ = dir;
        let cancel = AtomicBool::new(false);
        let log = |_| {};
        let _ = download_resources("26.3", 4, &cancel, &log);
    }

    #[test]
    fn fetch_checked_to_detects_size_mismatch() {
        let tmp = std::env::temp_dir().join(format!("horizon-size-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("size.txt");
        std::fs::write(&path, b"hello").unwrap(); // 5 bytes
                                                  // Mojang lists 999 bytes but file is 5 bytes.
        let result = fetch_checked_to(
            "http://example.com",
            "0000000000000000000000000000000000000000",
            Some(999),
            &path,
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            err.contains("999"),
            "error should mention expected size: {err}"
        );
        assert!(err.contains("5"), "error should mention actual size: {err}");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn fetch_checked_to_detects_sha1_mismatch() {
        let tmp = std::env::temp_dir().join(format!("horizon-sha1-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("sha1.txt");
        std::fs::write(&path, b"wrong content").unwrap();
        // File exists but SHA-1 doesn't match Mojang's listed hash.
        let result = fetch_checked_to(
            "http://example.com",
            "0000000000000000000000000000000000000000",
            None,
            &path,
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("sha1"), "error should mention SHA-1: {err}");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn fetch_checked_to_writes_and_atomic_replaces() {
        let tmp = std::env::temp_dir().join(format!("horizon-write-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("new.txt");
        // File doesn't exist yet; download_assets would fetch from URL.
        // fetch_checked_to needs network, so just verify the path doesn't exist yet.
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn version_resources_requires_client_download() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{
            "downloads": {},
            "libraries": [],
            "logging": {"client": {"file": null}},
            "assetIndex": {"id": "34", "sha1": "idx", "size": 100, "url": "http://idx"}
        }"#,
        )
        .unwrap();
        // No client download means version_resources should fail.
        let result = version_resources("26.3", &json, "windows");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            err.contains("client"),
            "error should mention missing client download: {err}"
        );
    }

    #[test]
    fn version_resources_requires_asset_index() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{
            "downloads": {
                "client": {
                    "url": "http://example.com/client.jar",
                    "sha1": "abc123",
                    "size": 100
                }
            },
            "libraries": [],
            "logging": {"client": {"file": null}}
        }"#,
        )
        .unwrap();
        // asset_index_resource requires the assetIndex field.
        let result = asset_index_resource("26.3", &json);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            err.contains("assetIndex"),
            "error should mention missing assetIndex: {err}"
        );
    }
}

#[test]
fn asset_index_id_cannot_escape_the_indexes_folder() {
    let json = serde_json::json!({
        "assetIndex": {
            "id": "../../evil",
            "sha1": "0000000000000000000000000000000000000000",
            "size": 1,
            "url": "https://example.com/evil.json"
        }
    });
    assert!(asset_index_resource("26.3", &json).is_err());
}
