//! Spike: verify the shape of GitHub's premium-request usage API.
//!
//! Usage:
//!   pbpaste | copilot-meter set-token      store PAT in the macOS Keychain
//!   copilot-meter fetch [fixture.json]     print per-day totals for this UTC month;
//!                                          optionally save scrubbed raw JSON
use std::io::{IsTerminal, Read};

use serde_json::{Value, json};
use time::OffsetDateTime;

const SERVICE: &str = "copilot-meter";
const ACCOUNT: &str = "github-pat";
const API: &str = "https://api.github.com";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("set-token") => set_token(),
        Some("poll") => poll(),
        Some("fetch") => fetch(args.get(1).map(String::as_str)),
        _ => Err("usage: copilot-meter set-token | fetch [fixture.json] | poll".into()),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())
}

fn set_token() -> Result<(), String> {
    let mut buf = String::new();
    if std::io::stdin().is_terminal() {
        eprint!("Paste GitHub PAT (input hidden), then press Enter: ");
        stty("-echo");
        let read = std::io::stdin().read_line(&mut buf);
        stty("echo");
        eprintln!();
        read.map_err(|e| e.to_string())?;
    } else {
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| e.to_string())?;
    }
    let token = buf.trim();
    if token.is_empty() {
        return Err("empty token on stdin (try: pbpaste | copilot-meter set-token)".into());
    }
    if !["github_pat_", "ghp_"].iter().any(|p| token.starts_with(p)) {
        return Err(format!(
            "stdin is not a GitHub token, refusing to store it: {}",
            describe(token)
        ));
    }
    entry()?.set_password(token).map_err(|e| e.to_string())?;
    println!(
        "stored in Keychain ({SERVICE}/{ACCOUNT}): {}",
        describe(token)
    );
    Ok(())
}

fn get(token: &str, path: &str) -> Result<Value, String> {
    let url = format!("{API}{path}");
    let mut resp = ureq::get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "copilot-meter-spike")
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body: Value = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    if status != 200 {
        let msg = body.get("message").and_then(Value::as_str).unwrap_or("");
        return Err(format!("GET {path} -> HTTP {status}: {msg}"));
    }
    Ok(body)
}

fn fetch(fixture: Option<&str>) -> Result<(), String> {
    let token = entry()?
        .get_password()
        .map_err(|e| format!("no token in Keychain: {e}"))?;
    let login = get(&token, "/user")
        .map_err(|e| format!("{e}\n  stored token: {}", describe(&token)))?["login"]
        .as_str()
        .ok_or("no login in /user response")?
        .to_string();

    let now = OffsetDateTime::now_utc();
    let (year, month, today) = (now.year(), u8::from(now.month()), now.day());
    let mut days = serde_json::Map::new();
    let mut total = 0.0;

    for day in 1..=today {
        let path = format!(
            "/users/{login}/settings/billing/premium_request/usage?year={year}&month={month}&day={day}"
        );
        let raw = get(&token, &path)?;
        let gross = copilot_meter::usage::parse_day(&raw);
        total += gross;
        println!("{year}-{month:02}-{day:02}  gross={gross:>8.2}  cumulative={total:>8.2}");
        days.insert(format!("{year}-{month:02}-{day:02}"), raw);
    }

    if let Some(path) = fixture {
        let scrubbed = scrub(json!(days), &login);
        std::fs::write(path, serde_json::to_string_pretty(&scrubbed).unwrap())
            .map_err(|e| e.to_string())?;
        println!("saved scrubbed fixture to {path}");
    }
    Ok(())
}

/// Replace the user's login anywhere it appears with a placeholder.
fn scrub(v: Value, login: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(login, "octocat")),
        Value::Array(a) => Value::Array(a.into_iter().map(|x| scrub(x, login)).collect()),
        Value::Object(o) => {
            Value::Object(o.into_iter().map(|(k, x)| (k, scrub(x, login))).collect())
        }
        other => other,
    }
}

/// Describe a token without revealing it: kind prefix and length only.
fn describe(token: &str) -> String {
    let kind = ["github_pat_", "ghp_", "gho_", "ghs_", "ghu_"]
        .iter()
        .find(|p| token.starts_with(**p))
        .copied()
        .unwrap_or("unrecognised prefix");
    format!("{kind}… ({} chars; fine-grained PATs are ~93)", token.len())
}

fn stty(arg: &str) {
    let _ = std::process::Command::new("stty")
        .arg(arg)
        .stdin(std::process::Stdio::inherit())
        .status();
}

/// Run one refresh cycle against the real API and the default database.
fn poll() -> Result<(), String> {
    use copilot_meter::{
        github::GithubApi,
        refresh::refresh,
        store::{Store, default_db_path},
    };

    let token = entry()?
        .get_password()
        .map_err(|e| format!("no token in Keychain: {e}"))?;
    let api = GithubApi::connect(token).map_err(|e| format!("{e:?}"))?;
    let path = default_db_path().map_err(|e| e.to_string())?;
    let store = Store::open(&path).map_err(|e| e.to_string())?;
    let total = refresh(&store, &api, OffsetDateTime::now_utc()).map_err(|e| format!("{e:?}"))?;
    println!(
        "month-to-date: {total:.2} credits (stored in {})",
        path.display()
    );
    Ok(())
}
