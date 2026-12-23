//! UPD-001 (docs/48) runtime-pack updater: verify, stage, activate, roll back.
//!
//! The shell owns the trust root. `PINNED_PUBLIC_KEY` is compiled into this
//! binary, so a pack only loads if it was signed by the key that shipped with
//! the shell — a replaced pack, a swapped signature or a mirrored update source
//! cannot promote itself.
//!
//! Layout under `<app_local_data_dir>/runtime/updates` (docs/48 §5.1):
//!
//! ```text
//! state/{active,pending,last_known_good,boot,blacklist,max_seq}.json
//! versions/<release_id>/{manifest.json,web/,bin/,content/}
//! staging/
//! ```
//!
//! Activation is deliberately *not* immediate: `download` only produces a
//! `pending` pointer, and the next start promotes it. That is what makes
//! "remote sync, restart to apply" true instead of a fiction, and it gives the
//! boot guard something to roll back to.
//!
//! The verification order must stay identical to `scripts/update_pack/verify.py`
//! (index sig → seq → compatibility → manifest sig → pack size/hash → tar
//! allowlist → per-file hash/mode) so both sides reject the same bytes with the
//! same `UPD_*` code.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const INDEX_SCHEMA: &str = "maestro.update.index/1";
pub const MANIFEST_SCHEMA: &str = "maestro.runtime.manifest/1";
const SIGNATURE_SCHEMA: &str = "maestro.signature/1";
const DEV_KEY_ID: &str = "dev-2026";

/// Compiled-in trust root. Only the public half; the secret never ships.
const PINNED_PUBLIC_KEY_JSON: &str = include_str!("../../../.devkeys/dev-2026.pub.json");

const MAX_FILES: usize = 20_000;
const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
const MAX_PACK_BYTES: u64 = MAX_TOTAL_BYTES + 64 * 1024 * 1024;
const MAX_ROLLBACKS: u32 = 2;

const SHELL_VERSION: &str = env!("CARGO_PKG_VERSION");
const CONTRACT_VERSION: &str = env!("MAESTRO_CONTRACT_VERSION");
const DB_SCHEMA_VERSION: &str = env!("MAESTRO_DB_SCHEMA_VERSION");

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct UpdateError {
    pub code: &'static str,
    pub message: String,
}

impl UpdateError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for UpdateError {}

type Result<T> = std::result::Result<T, UpdateError>;

fn io_err(code: &'static str, what: &str, err: std::io::Error) -> UpdateError {
    UpdateError::new(code, format!("{what}: {err}"))
}

// ---------------------------------------------------------------------------
// Paths and state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join("runtime").join("updates"),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn state(&self, name: &str) -> PathBuf {
        self.root.join("state").join(format!("{name}.json"))
    }

    fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    fn ensure(&self) -> Result<()> {
        for dir in [self.root.join("state"), self.versions(), self.staging()] {
            fs::create_dir_all(&dir)
                .map_err(|err| io_err("UPD_UNPACK", "cannot create the update directory", err))?;
        }
        Ok(())
    }

    fn read_json(&self, name: &str) -> Option<Value> {
        let bytes = fs::read(self.state(name)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn write_json(&self, name: &str, value: &Value) -> Result<()> {
        self.ensure()?;
        let path = self.state(name);
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_vec_pretty(value)
            .map_err(|err| UpdateError::new("UPD_MANIFEST_SCHEMA", err.to_string()))?;
        fs::write(&tmp, &body)
            .map_err(|err| io_err("UPD_UNPACK", "cannot write update state", err))?;
        // Same-directory rename: a crash leaves either the old or the new
        // pointer, never a half-written one (UPD-001 §5.2).
        fs::rename(&tmp, &path)
            .map_err(|err| io_err("UPD_UNPACK", "cannot replace update state", err))?;
        Ok(())
    }

    fn clear(&self, name: &str) {
        let _ = fs::remove_file(self.state(name));
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pointer {
    pub release_id: String,
    #[serde(default)]
    pub runtime_version: String,
}

impl Pointer {
    fn to_json(&self) -> Value {
        json!({ "release_id": self.release_id, "runtime_version": self.runtime_version })
    }

    fn from_json(value: &Value) -> Option<Self> {
        Some(Self {
            release_id: value.get("release_id")?.as_str()?.to_string(),
            runtime_version: value
                .get("runtime_version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    }
}

// ---------------------------------------------------------------------------
// Wire formats
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct IndexRelease {
    pub release_id: String,
    pub runtime_version: String,
    pub contract_version: String,
    pub min_shell_version: String,
    #[serde(default)]
    pub db_schema: Option<DbRange>,
    pub platform: String,
    pub arch: String,
    #[serde(default)]
    pub pack_format: String,
    pub manifest_url: String,
    #[serde(default)]
    pub manifest_sig_url: String,
    pub pack_url: String,
    pub pack_size: i64,
    pub pack_sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DbRange {
    pub min: String,
    pub max: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Index {
    pub schema: String,
    #[serde(default)]
    pub seq: i64,
    #[serde(default)]
    pub min_shell_version: String,
    pub releases: Vec<IndexRelease>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub size: i64,
    pub sha256: String,
    pub mode: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub schema: String,
    pub release_id: String,
    pub runtime_version: String,
    pub contract_version: String,
    pub min_shell_version: String,
    pub platform: String,
    pub arch: String,
    #[serde(default)]
    pub pack_format: String,
    pub files: Vec<FileEntry>,
    #[serde(default)]
    pub entrypoints: Value,
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Engine {
    paths: Paths,
    index_url: Option<String>,
    client: reqwest::blocking::Client,
    key: VerifyingKey,
    key_id: String,
}

impl Engine {
    pub fn new(data_dir: &Path, index_url_override: Option<String>) -> Result<Self> {
        let paths = Paths::new(data_dir);
        paths.ensure()?;
        let key_json: Value = serde_json::from_str(PINNED_PUBLIC_KEY_JSON).map_err(|err| {
            UpdateError::new(
                "UPD_SIG_INVALID",
                format!("pinned public key is not JSON: {err}"),
            )
        })?;
        let key_bytes = b64_decode(
            key_json
                .get("public_key")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    UpdateError::new("UPD_SIG_INVALID", "pinned key has no public_key")
                })?,
        )?;
        let key_array: [u8; 32] = key_bytes
            .as_slice()
            .try_into()
            .map_err(|_| UpdateError::new("UPD_SIG_INVALID", "pinned key is not 32 bytes"))?;
        let key = VerifyingKey::from_bytes(&key_array)
            .map_err(|err| UpdateError::new("UPD_SIG_INVALID", format!("bad pinned key: {err}")))?;
        let key_id = key_json
            .get("key_id")
            .and_then(Value::as_str)
            .unwrap_or(DEV_KEY_ID)
            .to_string();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|err| {
                UpdateError::new("UPD_NET", format!("cannot build HTTP client: {err}"))
            })?;
        let index_url = index_url_override.or_else(|| resolve_index_url(&paths));
        Ok(Self {
            paths,
            index_url,
            client,
            key,
            key_id,
        })
    }

    pub fn active(&self) -> Option<Pointer> {
        self.paths
            .read_json("active")
            .and_then(|value| Pointer::from_json(&value))
    }

    pub fn pending(&self) -> Option<Pointer> {
        self.paths
            .read_json("pending")
            .and_then(|value| Pointer::from_json(&value))
    }

    pub fn last_known_good(&self) -> Option<Pointer> {
        self.paths
            .read_json("last_known_good")
            .and_then(|value| Pointer::from_json(&value))
    }

    /// Directory that serves `web/` for the given pointer, if it is complete.
    pub fn web_dir(&self, pointer: &Pointer) -> Option<PathBuf> {
        let dir = self.paths.versions().join(&pointer.release_id).join("web");
        let index = dir.join("index.html");
        if index.is_file() {
            Some(dir)
        } else {
            None
        }
    }

    pub fn blacklist(&self) -> Vec<Value> {
        self.paths
            .read_json("blacklist")
            .and_then(|value| value.get("releases").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    }

    fn is_blacklisted(&self, release_id: &str) -> bool {
        self.blacklist()
            .iter()
            .any(|entry| entry.get("release_id").and_then(Value::as_str) == Some(release_id))
    }

    fn record_rollback(&self, release_id: &str) -> Result<()> {
        let mut releases = self.blacklist();
        let mut rollbacks = 0;
        for entry in releases.iter_mut() {
            if entry.get("release_id").and_then(Value::as_str) == Some(release_id) {
                rollbacks = entry.get("rollbacks").and_then(Value::as_u64).unwrap_or(0) + 1;
                entry["rollbacks"] = json!(rollbacks);
                break;
            }
        }
        if rollbacks == 0 {
            releases.push(json!({ "release_id": release_id, "rollbacks": 1 }));
        }
        self.paths
            .write_json("blacklist", &json!({ "releases": releases }))
    }

    fn max_seq(&self) -> i64 {
        self.paths
            .read_json("max_seq")
            .and_then(|value| value.get("seq").and_then(Value::as_i64))
            .unwrap_or(0)
    }

    // -- verification ----------------------------------------------------

    fn verify_signature(&self, payload: &[u8], signature_json: &[u8], what: &str) -> Result<()> {
        let document: Value = serde_json::from_slice(signature_json).map_err(|err| {
            UpdateError::new(
                "UPD_SIG_INVALID",
                format!("{what} signature is not JSON: {err}"),
            )
        })?;
        if document.get("schema").and_then(Value::as_str) != Some(SIGNATURE_SCHEMA) {
            return Err(UpdateError::new(
                "UPD_SIG_INVALID",
                format!("{what} signature schema is not {SIGNATURE_SCHEMA}"),
            ));
        }
        if document.get("alg").and_then(Value::as_str) != Some("ed25519") {
            return Err(UpdateError::new(
                "UPD_SIG_INVALID",
                format!("{what}: only ed25519 is accepted"),
            ));
        }
        if document.get("key_id").and_then(Value::as_str) != Some(self.key_id.as_str()) {
            return Err(UpdateError::new(
                "UPD_SIG_INVALID",
                format!("{what} was signed by a key this shell does not pin"),
            ));
        }
        let raw =
            b64_decode(document.get("sig").and_then(Value::as_str).ok_or_else(|| {
                UpdateError::new("UPD_SIG_INVALID", format!("{what} has no sig"))
            })?)?;
        let signature = Signature::from_slice(&raw)
            .map_err(|err| UpdateError::new("UPD_SIG_INVALID", format!("{what} sig: {err}")))?;
        self.key.verify(payload, &signature).map_err(|_| {
            UpdateError::new(
                "UPD_SIG_INVALID",
                format!("{what}: signature does not verify"),
            )
        })
    }

    fn fetch_limited(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        if !url_allowed(url) {
            return Err(UpdateError::new(
                "UPD_HTTP",
                format!("refusing non-https update URL in a release build: {url}"),
            ));
        }
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|err| UpdateError::new("UPD_NET", format!("GET {url}: {err}")))?;
        if !response.status().is_success() {
            return Err(UpdateError::new(
                "UPD_HTTP",
                format!("HTTP {} for {url}", response.status().as_u16()),
            ));
        }
        if let Some(length) = response.content_length() {
            if length > limit {
                return Err(UpdateError::new(
                    "UPD_SIZE",
                    format!("{url} advertises {length} bytes (limit {limit})"),
                ));
            }
        }
        let mut body = Vec::new();
        let mut limited = response.take(limit + 1);
        limited
            .read_to_end(&mut body)
            .map_err(|err| UpdateError::new("UPD_NET", format!("reading {url}: {err}")))?;
        if body.len() as u64 > limit {
            return Err(UpdateError::new(
                "UPD_SIZE",
                format!("{url} exceeds {limit} bytes"),
            ));
        }
        Ok(body)
    }

    fn platform(&self) -> &'static str {
        if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else {
            "linux"
        }
    }

    fn arch(&self) -> &'static str {
        if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x86_64"
        }
    }

    /// Step 1+2 of the chain: index signature, seq, entry selection, compatibility.
    pub fn check(&self) -> Result<CheckOutcome> {
        let Some(url) = self.index_url.clone() else {
            return Err(UpdateError::new(
                "UPD_HTTP",
                "no update source is configured",
            ));
        };
        let index_bytes = self.fetch_limited(&url, 4 * 1024 * 1024)?;
        let signature_bytes = self.fetch_limited(&format!("{url}.sig"), 64 * 1024)?;
        self.verify_signature(&index_bytes, &signature_bytes, "index")?;
        let index: Index = serde_json::from_slice(&index_bytes)
            .map_err(|err| UpdateError::new("UPD_MANIFEST_SCHEMA", format!("index: {err}")))?;
        if index.schema != INDEX_SCHEMA {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                format!("index schema is {}", index.schema),
            ));
        }
        if index.seq < self.max_seq() {
            return Err(UpdateError::new(
                "UPD_ROLLED_BACK_VERSION",
                format!(
                    "index seq {} is older than the last accepted {}",
                    index.seq,
                    self.max_seq()
                ),
            ));
        }
        if !version_at_least(SHELL_VERSION, &index.min_shell_version)? {
            return Err(UpdateError::new(
                "UPD_INCOMPATIBLE_SHELL",
                format!(
                    "index needs shell >= {}, running {SHELL_VERSION}",
                    index.min_shell_version
                ),
            ));
        }
        let mut matches: Vec<&IndexRelease> = index
            .releases
            .iter()
            .filter(|release| release.platform == self.platform() && release.arch == self.arch())
            .collect();
        if matches.is_empty() {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                format!(
                    "index has no release for {}/{}",
                    self.platform(),
                    self.arch()
                ),
            ));
        }
        if matches.len() > 1 {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                "index is ambiguous: several releases match this platform/arch",
            ));
        }
        let entry = matches.pop().expect("checked non-empty").clone();
        if entry.contract_version != CONTRACT_VERSION {
            return Err(UpdateError::new(
                "UPD_INCOMPATIBLE_CONTRACT",
                format!(
                    "pack speaks contract {}, this shell speaks {CONTRACT_VERSION}",
                    entry.contract_version
                ),
            ));
        }
        if !version_at_least(SHELL_VERSION, &entry.min_shell_version)? {
            return Err(UpdateError::new(
                "UPD_INCOMPATIBLE_SHELL",
                format!(
                    "pack needs shell >= {}, running {SHELL_VERSION}",
                    entry.min_shell_version
                ),
            ));
        }
        if let Some(range) = &entry.db_schema {
            if !(version_at_least(DB_SCHEMA_VERSION, &range.min)?
                && version_at_least(&range.max, DB_SCHEMA_VERSION)?)
            {
                return Err(UpdateError::new(
                    "UPD_DB_SCHEMA",
                    format!(
                        "db schema {DB_SCHEMA_VERSION} is outside the pack range {}..{}",
                        range.min, range.max
                    ),
                ));
            }
        }
        if entry.pack_format != "tar.gz" && entry.pack_format != "tar.zst" {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                format!("unsupported pack_format {:?}", entry.pack_format),
            ));
        }
        if entry.pack_size <= 0 || entry.pack_size as u64 > MAX_PACK_BYTES {
            return Err(UpdateError::new(
                "UPD_SIZE",
                format!("declared pack size {} is out of range", entry.pack_size),
            ));
        }
        if entry.pack_sha256.len() != 64
            || !entry.pack_sha256.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                "pack_sha256 is not a hex digest",
            ));
        }
        if self.is_blacklisted(&entry.release_id) {
            return Ok(CheckOutcome::Blacklisted(entry));
        }
        let active = self.active();
        if let Some(active) = active {
            if !version_at_least(&entry.runtime_version, &active.runtime_version)? {
                return Ok(CheckOutcome::UpToDate {
                    installed: active,
                    seq: index.seq,
                });
            }
        }
        Ok(CheckOutcome::Available {
            release: entry,
            seq: index.seq,
        })
    }

    /// Step 3+4: manifest signature, pack size/hash, extraction, per-file hashes.
    pub fn download(&self, release: &IndexRelease) -> Result<Pointer> {
        let manifest_bytes = self.fetch_limited(&release.manifest_url, 4 * 1024 * 1024)?;
        let signature_url = if release.manifest_sig_url.is_empty() {
            format!("{}.sig", release.manifest_url)
        } else {
            release.manifest_sig_url.clone()
        };
        let signature_bytes = self.fetch_limited(&signature_url, 64 * 1024)?;
        self.verify_signature(&manifest_bytes, &signature_bytes, "manifest")?;
        let manifest: Manifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|err| UpdateError::new("UPD_MANIFEST_SCHEMA", format!("manifest: {err}")))?;
        self.validate_manifest(&manifest, release)?;

        let pack_bytes = self.fetch_limited(&release.pack_url, release.pack_size as u64)?;
        if pack_bytes.len() as i64 != release.pack_size {
            return Err(UpdateError::new(
                "UPD_SIZE",
                format!(
                    "pack is {} bytes, index declares {}",
                    pack_bytes.len(),
                    release.pack_size
                ),
            ));
        }
        let digest = sha256_hex(&pack_bytes);
        if digest != release.pack_sha256 {
            return Err(UpdateError::new(
                "UPD_HASH_MISMATCH",
                format!("pack sha256 {digest} != {}", release.pack_sha256),
            ));
        }

        let version_dir = self.paths.versions().join(&release.release_id);
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)
                .map_err(|err| io_err("UPD_UNPACK", "cannot clear the stale version dir", err))?;
        }
        fs::create_dir_all(&version_dir)
            .map_err(|err| io_err("UPD_UNPACK", "cannot create the version dir", err))?;
        self.extract(&pack_bytes, &release.pack_format, &manifest, &version_dir)?;
        fs::write(version_dir.join("manifest.json"), &manifest_bytes)
            .map_err(|err| io_err("UPD_UNPACK", "cannot store the manifest", err))?;

        let pointer = Pointer {
            release_id: release.release_id.clone(),
            runtime_version: release.runtime_version.clone(),
        };
        // Staged, not active: the running UI keeps serving the old pack until the
        // next start (docs/48 §7).
        self.paths.write_json("pending", &pointer.to_json())?;
        Ok(pointer)
    }

    fn validate_manifest(&self, manifest: &Manifest, release: &IndexRelease) -> Result<()> {
        if manifest.schema != MANIFEST_SCHEMA {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                format!("manifest schema is {}", manifest.schema),
            ));
        }
        for (name, left, right) in [
            ("release_id", &manifest.release_id, &release.release_id),
            (
                "runtime_version",
                &manifest.runtime_version,
                &release.runtime_version,
            ),
            (
                "contract_version",
                &manifest.contract_version,
                &release.contract_version,
            ),
            ("platform", &manifest.platform, &release.platform),
            ("arch", &manifest.arch, &release.arch),
            ("pack_format", &manifest.pack_format, &release.pack_format),
        ] {
            if left != right {
                return Err(UpdateError::new(
                    "UPD_MANIFEST_SCHEMA",
                    format!("manifest {name} {left:?} disagrees with index {right:?}"),
                ));
            }
        }
        if !version_at_least(SHELL_VERSION, &manifest.min_shell_version)? {
            return Err(UpdateError::new(
                "UPD_INCOMPATIBLE_SHELL",
                format!(
                    "pack needs shell >= {}, running {SHELL_VERSION}",
                    manifest.min_shell_version
                ),
            ));
        }
        if manifest.files.len() > MAX_FILES {
            return Err(UpdateError::new(
                "UPD_SIZE",
                format!(
                    "manifest lists {} files (limit {MAX_FILES})",
                    manifest.files.len()
                ),
            ));
        }
        let mut total: u64 = 0;
        let mut previous = String::new();
        for entry in &manifest.files {
            validate_pack_path(&entry.path)?;
            if !previous.is_empty() && entry.path < previous {
                return Err(UpdateError::new(
                    "UPD_MANIFEST_SCHEMA",
                    "manifest files are not sorted",
                ));
            }
            previous = entry.path.clone();
            if entry.size < 0 || entry.size as u64 > MAX_FILE_BYTES {
                return Err(UpdateError::new(
                    "UPD_SIZE",
                    format!("{}: size {} is out of range", entry.path, entry.size),
                ));
            }
            if entry.sha256.len() != 64 {
                return Err(UpdateError::new(
                    "UPD_MANIFEST_SCHEMA",
                    format!("{}: sha256 is malformed", entry.path),
                ));
            }
            if entry.mode != "0644" && entry.mode != "0755" {
                return Err(UpdateError::new(
                    "UPD_MANIFEST_SCHEMA",
                    format!("{}: mode must be 0644 or 0755", entry.path),
                ));
            }
            total += entry.size as u64;
        }
        if total > MAX_TOTAL_BYTES {
            return Err(UpdateError::new(
                "UPD_SIZE",
                format!("manifest payload {total} bytes exceeds the pack limit"),
            ));
        }
        let web_index = manifest
            .entrypoints
            .get("web_index")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !manifest.files.iter().any(|entry| entry.path == web_index) {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                "entrypoints.web_index is not listed in files",
            ));
        }
        if let Some(daemon) = manifest.entrypoints.get("daemon").and_then(Value::as_str) {
            let expected = if cfg!(target_os = "windows") {
                "bin/maestro-daemon.exe"
            } else {
                "bin/maestro-daemon"
            };
            if daemon != expected {
                return Err(UpdateError::new(
                    "UPD_PACK_EXEC",
                    format!("daemon entrypoint must be {expected}, not {daemon}"),
                ));
            }
        }
        for entry in &manifest.files {
            let is_daemon = manifest.entrypoints.get("daemon").and_then(Value::as_str)
                == Some(entry.path.as_str());
            if entry.mode == "0755" && !is_daemon {
                return Err(UpdateError::new(
                    "UPD_PACK_EXEC",
                    format!("executable outside the allowlist: {}", entry.path),
                ));
            }
        }
        Ok(())
    }

    /// Step 5: tar allowlist + per-file hash/mode. Nothing is written outside
    /// `dest`, and nothing that the signed manifest does not mention is written.
    fn extract(&self, pack: &[u8], format: &str, manifest: &Manifest, dest: &Path) -> Result<()> {
        let declared: std::collections::BTreeMap<&str, &FileEntry> = manifest
            .files
            .iter()
            .map(|entry| (entry.path.as_str(), entry))
            .collect();
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let reader: Box<dyn Read> = match format {
            "tar.gz" => Box::new(flate2::read::GzDecoder::new(pack)),
            "tar.zst" => Box::new(
                zstd::stream::read::Decoder::new(pack)
                    .map_err(|err| UpdateError::new("UPD_PACK_FORMAT", format!("zstd: {err}")))?,
            ),
            other => {
                return Err(UpdateError::new(
                    "UPD_PACK_FORMAT",
                    format!("unsupported pack format {other:?}"),
                ))
            }
        };
        let mut archive = tar::Archive::new(reader);
        let entries = archive
            .entries()
            .map_err(|err| UpdateError::new("UPD_MANIFEST_SCHEMA", format!("tar: {err}")))?;
        for entry in entries {
            let entry = entry
                .map_err(|err| UpdateError::new("UPD_MANIFEST_SCHEMA", format!("tar: {err}")))?;
            if !entry.header().entry_type().is_file() {
                return Err(UpdateError::new(
                    "UPD_PATH_ESCAPE",
                    "pack contains an entry that is not a regular file",
                ));
            }
            let path = entry
                .path()
                .map_err(|err| UpdateError::new("UPD_PATH_ESCAPE", format!("tar path: {err}")))?
                .to_string_lossy()
                .to_string();
            validate_pack_path(&path)?;
            let Some(wanted) = declared.get(path.as_str()) else {
                return Err(UpdateError::new(
                    "UPD_MANIFEST_SCHEMA",
                    format!("undeclared pack entry {path:?}"),
                ));
            };
            if !seen.insert(path.clone()) {
                return Err(UpdateError::new(
                    "UPD_MANIFEST_SCHEMA",
                    format!("duplicate pack entry {path:?}"),
                ));
            }
            if entry.size() as i64 != wanted.size {
                return Err(UpdateError::new(
                    "UPD_HASH_MISMATCH",
                    format!("{path}: {} bytes != declared {}", entry.size(), wanted.size),
                ));
            }
            let mut data = Vec::with_capacity(wanted.size as usize);
            entry
                .take(wanted.size as u64 + 1)
                .read_to_end(&mut data)
                .map_err(|err| io_err("UPD_UNPACK", "cannot read the pack entry", err))?;
            if sha256_hex(&data) != wanted.sha256 {
                return Err(UpdateError::new(
                    "UPD_HASH_MISMATCH",
                    format!("{path}: content hash mismatch"),
                ));
            }
            let target = dest.join(&path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|err| io_err("UPD_UNPACK", "cannot create pack directories", err))?;
            }
            fs::write(&target, &data)
                .map_err(|err| io_err("UPD_UNPACK", "cannot write a pack file", err))?;
            set_mode(&target, &wanted.mode);
        }
        let missing: Vec<&str> = declared
            .keys()
            .filter(|path| !seen.contains(**path))
            .copied()
            .collect();
        if !missing.is_empty() {
            return Err(UpdateError::new(
                "UPD_MANIFEST_SCHEMA",
                format!("manifest lists files the pack does not contain: {missing:?}"),
            ));
        }
        Ok(())
    }

    // -- activation ------------------------------------------------------

    /// Promote a staged pack on the next start, then arm the boot guard.
    pub fn prepare_boot(&self) -> Result<BootReport> {
        let mut promoted = None;
        if let Some(pending) = self.pending() {
            if self.web_dir(&pending).is_some() {
                if let Some(previous) = self.active() {
                    self.paths
                        .write_json("last_known_good", &previous.to_json())?;
                }
                self.paths.write_json("active", &pending.to_json())?;
                self.paths.clear("pending");
                promoted = Some(pending.clone());
            } else {
                // A pending pointer whose files are gone is worthless; drop it
                // instead of refusing to start.
                self.paths.clear("pending");
            }
        }

        let active = self.active();
        let mut rolled_back = None;
        if let (Some(active), Some(boot)) = (&active, self.paths.read_json("boot")) {
            let same =
                boot.get("release_id").and_then(Value::as_str) == Some(active.release_id.as_str());
            let attempts = boot.get("attempts").and_then(Value::as_u64).unwrap_or(0);
            if same && attempts >= MAX_ROLLBACKS as u64 {
                rolled_back = self.rollback_to_previous()?;
            }
        }

        match self.active() {
            Some(active) => {
                let attempts = self
                    .paths
                    .read_json("boot")
                    .filter(|boot| {
                        boot.get("release_id").and_then(Value::as_str)
                            == Some(active.release_id.as_str())
                    })
                    .and_then(|boot| boot.get("attempts").and_then(Value::as_u64))
                    .unwrap_or(0);
                self.paths.write_json(
                    "boot",
                    &json!({ "release_id": active.release_id, "attempts": attempts + 1 }),
                )?;
            }
            None => self
                .paths
                .write_json("boot", &json!({ "release_id": null, "attempts": 0 }))?,
        }

        Ok(BootReport {
            promoted,
            rolled_back,
            active: self.active(),
        })
    }

    /// Called once the UI actually rendered: the new pack is healthy.
    pub fn confirm_boot(&self) -> Result<()> {
        match self.active() {
            Some(active) => {
                self.paths.write_json(
                    "boot",
                    &json!({ "release_id": active.release_id, "attempts": 0, "healthy": true }),
                )?;
                let seq = self.max_seq();
                self.paths.write_json("max_seq", &json!({ "seq": seq }))?;
            }
            None => self
                .paths
                .write_json("boot", &json!({ "release_id": null, "attempts": 0 }))?,
        }
        Ok(())
    }

    fn rollback_to_previous(&self) -> Result<Option<Pointer>> {
        let Some(failed) = self.active() else {
            return Ok(None);
        };
        self.record_rollback(&failed.release_id)?;
        let previous = self.last_known_good();
        match &previous {
            Some(pointer) if self.web_dir(pointer).is_some() => {
                self.paths.write_json("active", &pointer.to_json())?;
            }
            _ => self.paths.clear("active"),
        }
        self.paths.clear("last_known_good");
        self.paths.clear("boot");
        Ok(Some(previous.unwrap_or(Pointer {
            release_id: "<builtin>".to_string(),
            runtime_version: SHELL_VERSION.to_string(),
        })))
    }

    pub fn rollback(&self) -> Result<Option<Pointer>> {
        self.rollback_to_previous()
    }

    /// Explicit activation of the staged pack (used by `--update-apply` in tests
    /// and by the "restart now" path once the IPC surface exists).
    pub fn apply_pending(&self) -> Result<Pointer> {
        let Some(pending) = self.pending() else {
            return Err(UpdateError::new("UPD_UNPACK", "nothing is staged"));
        };
        if self.web_dir(&pending).is_none() {
            return Err(UpdateError::new(
                "UPD_UNPACK",
                format!("staged pack {} is incomplete", pending.release_id),
            ));
        }
        if let Some(previous) = self.active() {
            self.paths
                .write_json("last_known_good", &previous.to_json())?;
        }
        self.paths.write_json("active", &pending.to_json())?;
        self.paths.clear("pending");
        self.paths.write_json(
            "boot",
            &json!({ "release_id": pending.release_id, "attempts": 1 }),
        )?;
        Ok(pending)
    }

    pub fn record_seq(&self, seq: i64) -> Result<()> {
        if seq > self.max_seq() {
            self.paths.write_json("max_seq", &json!({ "seq": seq }))?;
        }
        Ok(())
    }

    pub fn status(&self) -> Value {
        json!({
            "shell_version": SHELL_VERSION,
            "contract_version": CONTRACT_VERSION,
            "db_schema_version": DB_SCHEMA_VERSION,
            "platform": self.platform(),
            "arch": self.arch(),
            "index_url": self.index_url,
            "active": self.active().map(|pointer| pointer.to_json()),
            "pending": self.pending().map(|pointer| pointer.to_json()),
            "last_known_good": self.last_known_good().map(|pointer| pointer.to_json()),
            "max_seq": self.max_seq(),
            "blacklist": self.blacklist(),
            "root": self.paths.root().to_string_lossy(),
        })
    }
}

#[derive(Debug)]
pub struct BootReport {
    pub promoted: Option<Pointer>,
    pub rolled_back: Option<Pointer>,
    pub active: Option<Pointer>,
}

#[derive(Debug)]
pub enum CheckOutcome {
    Available { release: IndexRelease, seq: i64 },
    UpToDate { installed: Pointer, seq: i64 },
    Blacklisted(IndexRelease),
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Transport policy: https everywhere, with one carve-out — plain http is
/// accepted only for loopback hosts, so a developer machine can serve the same
/// signed pack the CDN would (docs/48 §10.7 "开发阶段更新源指向本机"). Signature
/// verification still decides whether anything is installed, so loopback http
/// does not widen the trust boundary.
fn url_allowed(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(stripped) = host.strip_prefix('[') {
        stripped.split(']').next().unwrap_or_default()
    } else {
        host.split(':').next().unwrap_or_default()
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

fn resolve_index_url(paths: &Paths) -> Option<String> {
    if let Ok(value) = std::env::var("MAESTRO_UPDATE_INDEX_URL") {
        let value = value.trim().to_string();
        if !value.is_empty() {
            return Some(
                value
                    .replace("{platform}", platform())
                    .replace("{arch}", arch()),
            );
        }
    }
    let dev_config = paths.root().parent()?.parent()?.join("update.dev.json");
    if let Ok(bytes) = fs::read(dev_config) {
        if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
            if let Some(url) = value.get("index_url").and_then(Value::as_str) {
                return Some(
                    url.replace("{platform}", platform())
                        .replace("{arch}", arch()),
                );
            }
        }
    }
    None
}

fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    }
}

fn validate_pack_path(path: &str) -> Result<()> {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return Err(UpdateError::new(
            "UPD_PATH_ESCAPE",
            format!("illegal pack path {path:?}"),
        ));
    }
    for component in Path::new(path).components() {
        match component {
            Component::Normal(_) => {}
            _ => {
                return Err(UpdateError::new(
                    "UPD_PATH_ESCAPE",
                    format!("pack path escapes the target dir: {path:?}"),
                ))
            }
        }
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(UpdateError::new(
            "UPD_PATH_ESCAPE",
            format!("degenerate pack path {path:?}"),
        ));
    }
    Ok(())
}

fn version_at_least(left: &str, right: &str) -> Result<bool> {
    use semver::Version;
    if right.is_empty() {
        return Ok(true);
    }
    let left = Version::parse(left).map_err(|err| {
        UpdateError::new("UPD_MANIFEST_SCHEMA", format!("version {left:?}: {err}"))
    })?;
    let right = Version::parse(right).map_err(|err| {
        UpdateError::new("UPD_MANIFEST_SCHEMA", format!("version {right:?}: {err}"))
    })?;
    Ok(left >= right)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn b64_decode(text: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|err| UpdateError::new("UPD_SIG_INVALID", format!("base64: {err}")))
}

fn set_mode(path: &Path, mode: &str) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let bits = u32::from_str_radix(mode, 8).unwrap_or(0o644);
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(bits));
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
}

// ---------------------------------------------------------------------------
// Test/CLI surface
// ---------------------------------------------------------------------------

fn data_dir_from_args(args: &[String]) -> PathBuf {
    for pair in args.windows(2) {
        if pair[0] == "--data-dir" {
            return PathBuf::from(&pair[1]);
        }
    }
    if let Ok(value) = std::env::var("MAESTRO_DATA_DIR") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    default_data_dir()
}

fn default_data_dir() -> PathBuf {
    if let Ok(value) = std::env::var("HOME") {
        #[cfg(target_os = "macos")]
        return PathBuf::from(value).join("Library/Application Support/local.maestro.desktop");
        #[cfg(not(target_os = "macos"))]
        let _ = value;
    }
    if let Ok(value) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(value).join("local.maestro.desktop");
    }
    PathBuf::from(".maestro-data")
}

fn cli_index_override(args: &[String]) -> Option<String> {
    for pair in args.windows(2) {
        if pair[0] == "--update-index-url" {
            return Some(pair[1].clone());
        }
    }
    None
}

/// `--update-check|--update-status|--update-download|--update-apply|--update-rollback`
/// run without a window so the whole chain can be verified from a terminal.
pub fn maybe_run_from_args() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args
        .iter()
        .find(|arg| arg.starts_with("--update-"))?
        .clone();
    if command == "--update-index-url" {
        return None;
    }
    let data_dir = data_dir_from_args(&args);
    let engine = match Engine::new(&data_dir, cli_index_override(&args)) {
        Ok(engine) => engine,
        Err(err) => {
            println!("{}", error_json(&err));
            return Some(1);
        }
    };
    let result = match command.as_str() {
        "--update-status" => Ok(engine.status()),
        "--update-check" => engine.check().map(|outcome| match outcome {
            CheckOutcome::Available { release, seq } => json!({
                "outcome": "available",
                "release_id": release.release_id,
                "runtime_version": release.runtime_version,
                "pack_size": release.pack_size,
                "seq": seq,
            }),
            CheckOutcome::UpToDate { installed, seq } => json!({
                "outcome": "up_to_date",
                "installed": installed.to_json(),
                "seq": seq,
            }),
            CheckOutcome::Blacklisted(release) => json!({
                "outcome": "blacklisted",
                "release_id": release.release_id,
            }),
        }),
        "--update-download" => engine.check().and_then(|outcome| match outcome {
            CheckOutcome::Available { release, seq } => {
                let pointer = engine.download(&release)?;
                engine.record_seq(seq)?;
                Ok(json!({
                    "outcome": "staged",
                    "release_id": pointer.release_id,
                    "runtime_version": pointer.runtime_version,
                    "restart_required": true,
                }))
            }
            CheckOutcome::UpToDate { installed, .. } => Ok(json!({
                "outcome": "up_to_date",
                "installed": installed.to_json(),
            })),
            CheckOutcome::Blacklisted(release) => Ok(json!({
                "outcome": "blacklisted",
                "release_id": release.release_id,
            })),
        }),
        // Exactly what `setup` runs at startup: consume a staged pack or roll a
        // bad one back. Exposed so the boot path can be checked without a GUI.
        "--update-boot" => engine.prepare_boot().map(|boot| {
            json!({
                "outcome": "booted",
                "active": boot.active.map(|pointer| pointer.to_json()),
                "promoted": boot.promoted.map(|pointer| pointer.to_json()),
                "rolled_back": boot.rolled_back.map(|pointer| pointer.to_json()),
            })
        }),
        "--update-apply" => engine
            .apply_pending()
            .map(|pointer| json!({ "outcome": "activated", "release_id": pointer.release_id })),
        "--update-rollback" => engine.rollback().map(
            |pointer| json!({ "outcome": "rolled_back", "active": pointer.map(|p| p.to_json()) }),
        ),
        _ => Ok(
            json!({ "error": { "code": "UPD_UNPACK", "message": format!("unknown command {command}") } }),
        ),
    };
    match result {
        Ok(value) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&value).unwrap_or_default()
            );
            Some(0)
        }
        Err(err) => {
            println!("{}", error_json(&err));
            Some(1)
        }
    }
}

fn error_json(err: &UpdateError) -> String {
    serde_json::to_string_pretty(&json!({
        "error": { "code": err.code, "message": err.message }
    }))
    .unwrap_or_else(|_| format!("{}: {}", err.code, err.message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-upd-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn engine(dir: &Path) -> Engine {
        Engine::new(
            dir,
            Some("https://updates.example.invalid/index.json".to_string()),
        )
        .unwrap()
    }

    #[test]
    fn transport_allows_https_and_loopback_http_only() {
        assert!(url_allowed("https://cdn.example.com/a.json"));
        assert!(url_allowed(
            "http://127.0.0.1:8787/stable/macos/x86_64/index.json"
        ));
        assert!(url_allowed("http://localhost:8787/x"));
        assert!(url_allowed("http://[::1]:8787/x"));
        assert!(url_allowed("http://user:pw@127.0.0.1:8787/x"));
        // Anything that is not loopback must not slip through as plain http.
        assert!(!url_allowed("http://cdn.example.com/a.json"));
        assert!(!url_allowed("http://127.0.0.1.evil.com/a.json"));
        assert!(!url_allowed("http://10.0.0.5/a.json"));
        assert!(!url_allowed("ftp://127.0.0.1/a.json"));
        assert!(!url_allowed("file:///etc/passwd"));
        assert!(!url_allowed(""));
    }

    #[test]
    fn version_gate_uses_semver_ordering() {
        assert!(version_at_least("1.4.4", "1.4.3").unwrap());
        assert!(version_at_least("1.4.4", "1.4.4").unwrap());
        assert!(!version_at_least("1.4.3", "1.4.4").unwrap());
        assert!(version_at_least("2.0.0", "1.99.99").unwrap());
        // The trap that bit the first dev pack: a prerelease sorts *below* the
        // release with the same core version, so `--min-shell 0.0.1` rejects a
        // shell that reports `0.0.1-beat.1`.
        assert!(!version_at_least("0.0.1-beat.1", "0.0.1").unwrap());
        assert!(version_at_least("0.0.1-beat.2", "0.0.1-beat.1").unwrap());
        assert!(version_at_least("0.0.1-beat.1", "0.0.1-beat.1").unwrap());
        assert!(version_at_least("1.4.4", "garbage").is_err());
    }

    #[test]
    fn pack_paths_cannot_escape_the_version_dir() {
        for good in ["web/index.html", "bin/maestro-daemon", "content/a/b.json"] {
            validate_pack_path(good).unwrap();
        }
        for bad in [
            "../escape",
            "/etc/passwd",
            "web/../../escape",
            "web//index.html",
            "web/./index.html",
            "web\\index.html",
            "",
            "web/index.html/",
        ] {
            assert!(validate_pack_path(bad).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn sha256_matches_the_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn state_files_round_trip_and_seq_never_regresses() {
        let dir = temp_dir("state");
        let engine = engine(&dir);
        assert!(engine.active().is_none());

        engine.record_seq(5).unwrap();
        engine.record_seq(3).unwrap();
        assert_eq!(engine.max_seq(), 5, "an older index must not lower the bar");

        engine
            .paths
            .write_json(
                "pending",
                &Pointer {
                    release_id: "rt-1".to_string(),
                    runtime_version: "1.4.4".to_string(),
                }
                .to_json(),
            )
            .unwrap();
        assert_eq!(engine.pending().unwrap().release_id, "rt-1");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn boot_without_a_staged_pack_reports_the_builtin_ui() {
        let dir = temp_dir("boot-empty");
        let engine = engine(&dir);
        let report = engine.prepare_boot().unwrap();
        assert!(report.promoted.is_none());
        assert!(report.rolled_back.is_none());
        assert!(report.active.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_pending_without_a_staged_pack_is_an_error() {
        let dir = temp_dir("apply-empty");
        let engine = engine(&dir);
        let err = engine.apply_pending().unwrap_err();
        assert_eq!(err.code, "UPD_UNPACK");
        let _ = fs::remove_dir_all(&dir);
    }

    fn fake_pack(engine: &Engine, release_id: &str, runtime_version: &str) {
        let pointer = Pointer {
            release_id: release_id.to_string(),
            runtime_version: runtime_version.to_string(),
        };
        let web = engine.paths.versions().join(release_id).join("web");
        fs::create_dir_all(&web).unwrap();
        fs::write(web.join("index.html"), b"<html></html>").unwrap();
        engine
            .paths
            .write_json("pending", &pointer.to_json())
            .unwrap();
    }

    #[test]
    fn a_staged_pack_is_promoted_and_the_previous_one_is_remembered() {
        let dir = temp_dir("promote");
        let engine = engine(&dir);

        fake_pack(&engine, "rt-1", "1.4.4");
        let first = engine.prepare_boot().unwrap();
        assert_eq!(first.promoted.unwrap().release_id, "rt-1");
        assert_eq!(first.active.unwrap().release_id, "rt-1");
        assert!(engine.last_known_good().is_none());
        engine.confirm_boot().unwrap();

        fake_pack(&engine, "rt-2", "1.4.5");
        let second = engine.prepare_boot().unwrap();
        assert_eq!(second.promoted.unwrap().release_id, "rt-2");
        assert_eq!(engine.active().unwrap().release_id, "rt-2");
        assert_eq!(
            engine.last_known_good().unwrap().release_id,
            "rt-1",
            "rollback needs the previous version to still be on disk"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_failed_boots_roll_back_and_blacklist_the_release() {
        let dir = temp_dir("rollback");
        let engine = engine(&dir);

        fake_pack(&engine, "rt-1", "1.4.4");
        engine.prepare_boot().unwrap();
        engine.confirm_boot().unwrap();

        fake_pack(&engine, "rt-2", "1.4.5");
        engine.prepare_boot().unwrap();
        // Boot twice without the UI ever confirming health.
        engine
            .paths
            .write_json("boot", &json!({ "release_id": "rt-2", "attempts": 1 }))
            .unwrap();
        engine.prepare_boot().unwrap();
        let report = engine.prepare_boot().unwrap();

        assert_eq!(report.rolled_back.unwrap().release_id, "rt-1");
        assert_eq!(engine.active().unwrap().release_id, "rt-1");
        assert!(engine.is_blacklisted("rt-2"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pending_pointer_whose_files_vanished_is_dropped_not_fatal() {
        let dir = temp_dir("pending-gone");
        let engine = engine(&dir);
        let pointer = Pointer {
            release_id: "rt-ghost".to_string(),
            runtime_version: "1.4.4".to_string(),
        };
        engine
            .paths
            .write_json("pending", &pointer.to_json())
            .unwrap();
        let report = engine.prepare_boot().unwrap();
        assert!(report.promoted.is_none());
        assert!(engine.pending().is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
