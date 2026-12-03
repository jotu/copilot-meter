//! GitHub token storage in the macOS Keychain.
const SERVICE: &str = "copilot-meter";
const ACCOUNT: &str = "github-pat";

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())
}

pub fn load() -> Result<String, String> {
    entry()?
        .get_password()
        .map_err(|e| format!("no token in Keychain: {e}"))
}

/// Validate that `token` looks like a GitHub token, then store it. Returns a description of what
/// was stored (kind and length only, never the token).
pub fn save(token: &str) -> Result<String, String> {
    let token = token.trim();
    if !["github_pat_", "ghp_"].iter().any(|p| token.starts_with(p)) {
        return Err(format!("that is not a GitHub token: {}", describe(token)));
    }
    entry()?.set_password(token).map_err(|e| e.to_string())?;
    Ok(describe(token))
}

/// Describe a token without revealing it: kind prefix and length only.
pub fn describe(token: &str) -> String {
    let kind = ["github_pat_", "ghp_", "gho_", "ghs_", "ghu_"]
        .iter()
        .find(|p| token.starts_with(**p))
        .copied()
        .unwrap_or("unrecognised prefix");
    format!("{kind}… ({} chars; fine-grained PATs are ~93)", token.len())
}
