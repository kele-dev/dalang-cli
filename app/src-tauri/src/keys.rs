//! API keys in Windows Credential Manager.
//!
//! A key is stored under the service `dev.kele.mandor` with the variable name as the
//! user (`ANTHROPIC_API_KEY`, `CODEX_API_KEY`, ...). When a task starts, a stored key is
//! passed to the worker under that variable, unless the variable is already set in the
//! environment, which keeps working as before. The window can save, replace and delete
//! a key and see whether one is stored; it never gets a key back.
//!
//! Only API keys go here. Subscription logins (Claude, ChatGPT, Google) are never read
//! or stored by Mandor.

use mandor_adapters::{HostEnv, adapter_for};
use mandor_core::{CliId, tr};
use serde::Serialize;

/// Every variable some adapter reads an API key from, in a stable order.
pub(crate) fn key_vars() -> Vec<&'static str> {
    let mut vars: Vec<&'static str> = Vec::new();
    for cli in CliId::ALL {
        if let Ok(a) = adapter_for(cli) {
            for v in a.api_key_vars() {
                if !vars.contains(v) {
                    vars.push(v);
                }
            }
        }
    }
    vars
}

fn is_key_var(name: &str) -> bool {
    key_vars().contains(&name)
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct KeyStatus {
    pub var: &'static str,
    /// Which CLIs read this variable.
    pub used_by: Vec<&'static str>,
    /// Set in Mandor's own environment (takes precedence).
    pub in_env: bool,
    /// Stored in Credential Manager.
    pub stored: bool,
}

pub(crate) fn statuses(process: &HostEnv) -> Vec<KeyStatus> {
    key_vars()
        .into_iter()
        .map(|var| KeyStatus {
            var,
            used_by: CliId::ALL
                .iter()
                .filter(|c| adapter_for(**c).is_ok_and(|a| a.api_key_vars().contains(&var)))
                .map(|c| c.display_name())
                .collect(),
            in_env: process.non_empty(var).is_some(),
            stored: store::get(var).is_some(),
        })
        .collect()
}

/// Adds stored keys to `host` for variables the environment leaves empty.
pub(crate) fn apply_stored(host: &mut HostEnv) {
    for var in key_vars() {
        if host.non_empty(var).is_none()
            && let Some(key) = store::get(var)
        {
            host.set(var, key);
        }
    }
}

pub(crate) fn supported() -> bool {
    store::SUPPORTED
}

pub(crate) fn save(var: &str, key: &str) -> Result<(), String> {
    if !is_key_var(var) {
        return Err(unknown_var(var));
    }
    let key = key.trim();
    if key.is_empty() {
        return Err(tr!("The API key is empty", "API key kosong"));
    }
    if key.chars().any(char::is_control) || key.contains(' ') {
        return Err(tr!(
            "The API key has a space or a control character; copy it again from the provider's console",
            "API key berisi spasi atau karakter kontrol; salin ulang dari konsol penyedianya"
        ));
    }
    store::set(var, key)
}

pub(crate) fn delete(var: &str) -> Result<(), String> {
    if !is_key_var(var) {
        return Err(unknown_var(var));
    }
    store::delete(var)
}

fn unknown_var(var: &str) -> String {
    tr!(
        "{var} is not an API key variable Mandor knows",
        "{var} bukan variabel API key yang dikenal Mandor"
    )
}

#[cfg(windows)]
mod store {
    /// The Credential Manager service name; the variable name is the user.
    const SERVICE: &str = "dev.kele.mandor";

    pub const SUPPORTED: bool = true;

    fn entry(var: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, var).map_err(|e| e.to_string())
    }

    pub fn get(var: &str) -> Option<String> {
        entry(var)
            .ok()?
            .get_password()
            .ok()
            .filter(|k| !k.is_empty())
    }

    pub fn set(var: &str, key: &str) -> Result<(), String> {
        entry(var)?
            .set_password(key)
            .map_err(|e| format!("Credential Manager: {e}"))
    }

    pub fn delete(var: &str) -> Result<(), String> {
        match entry(var)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("Credential Manager: {e}")),
        }
    }
}

#[cfg(not(windows))]
mod store {
    pub const SUPPORTED: bool = false;

    pub fn get(_var: &str) -> Option<String> {
        None
    }

    pub fn set(_var: &str, _key: &str) -> Result<(), String> {
        Err(mandor_core::tr!(
            "API keys can only be stored on Windows; use an environment variable on this system",
            "Penyimpanan API key ada di Windows; di sistem ini pakai variabel environment"
        ))
    }

    pub fn delete(_var: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_vars_cover_claude_and_codex_once_each() {
        let vars = key_vars();
        assert!(vars.contains(&"ANTHROPIC_API_KEY"));
        assert!(vars.contains(&"CODEX_API_KEY"));
        let mut sorted = vars.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), vars.len());
    }

    #[test]
    fn unknown_variables_and_bad_keys_are_refused() {
        assert!(save("PATH", "x").is_err());
        assert!(save("ANTHROPIC_API_KEY", "  ").is_err());
        assert!(save("ANTHROPIC_API_KEY", "sk ant").is_err());
        assert!(delete("HOME").is_err());
    }

    #[test]
    fn the_environment_wins_over_a_stored_key() {
        let mut host = HostEnv::from_pairs([("ANTHROPIC_API_KEY", "from-env")]);
        apply_stored(&mut host);
        assert_eq!(host.get("ANTHROPIC_API_KEY"), Some("from-env"));
    }
}
