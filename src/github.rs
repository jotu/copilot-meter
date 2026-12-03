//! Thin adapter from GitHub's billing REST API to [`UsageApi`]. Not unit tested: all of its
//! logic that matters (caching, error handling) lives behind the trait in `refresh`.
use serde_json::Value;
use time::Date;

use crate::refresh::{ApiError, UsageApi};
use crate::usage::{ModelUsage, parse_models};

const API: &str = "https://api.github.com";

pub struct GithubApi {
    token: String,
    login: String,
}

impl GithubApi {
    /// Validate the token and look up the user's login.
    pub fn connect(token: String) -> Result<Self, ApiError> {
        let user = get(&token, "/user")?;
        let login = user["login"]
            .as_str()
            .ok_or_else(|| ApiError::Transient("no login in /user response".into()))?
            .to_string();
        Ok(Self { token, login })
    }
}

impl UsageApi for GithubApi {
    fn fetch_day(&self, date: Date) -> Result<Vec<ModelUsage>, ApiError> {
        let path = format!(
            "/users/{}/settings/billing/premium_request/usage?year={}&month={}&day={}",
            self.login,
            date.year(),
            u8::from(date.month()),
            date.day()
        );
        Ok(parse_models(&get(&self.token, &path)?))
    }
}

fn get(token: &str, path: &str) -> Result<Value, ApiError> {
    let mut resp = ureq::get(format!("{API}{path}"))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "copilot-meter")
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .map_err(|e| ApiError::Transient(e.to_string()))?;
    match resp.status().as_u16() {
        200 => resp
            .body_mut()
            .read_json()
            .map_err(|e| ApiError::Transient(e.to_string())),
        401 | 403 => Err(ApiError::Unauthorized),
        other => Err(ApiError::Transient(format!("GET {path} -> HTTP {other}"))),
    }
}
