//! copilot-meter: menubar gauge for GitHub Copilot AI-credit usage.
//!
//! No arguments: run the menubar app. Subcommands are for setup and debugging:
//!   copilot-meter set-token   store a PAT in the macOS Keychain (hidden prompt)
//!   copilot-meter poll        run one refresh against the real API and print the total
//!   copilot-meter fetch [f]   print per-day totals; optionally save a scrubbed fixture
mod ui;

use std::io::{IsTerminal, Read};

use copilot_meter::github::GithubApi;
use copilot_meter::refresh::refresh;
use copilot_meter::store::{Store, default_db_path};
use copilot_meter::{token, usage::parse_day};
use serde_json::{Value, json};
use time::OffsetDateTime;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => ui::run(),
        Some("set-token") => set_token(),
        Some("poll") => poll(),
        Some("fetch") => fetch(args.get(1).map(String::as_str)),
        _ => Err("usage: copilot-meter [set-token | poll | fetch [fixture.json]]".into()),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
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
    println!("stored in Keychain: {}", token::save(&buf)?);
    Ok(())
}

fn stty(arg: &str) {
    let _ = std::process::Command::new("stty")
        .arg(arg)
        .stdin(std::process::Stdio::inherit())
        .status();
}

/// Run one refresh cycle against the real API and the default database.
fn poll() -> Result<(), String> {
    let api = GithubApi::connect(token::load()?).map_err(|e| format!("{e:?}"))?;
    let path = default_db_path().map_err(|e| e.to_string())?;
    let store = Store::open(&path).map_err(|e| e.to_string())?;
    let total = refresh(&store, &api, OffsetDateTime::now_utc()).map_err(|e| format!("{e:?}"))?;
    println!(
        "month-to-date: {total:.2} credits (stored in {})",
        path.display()
    );
    Ok(())
}

/// Raw per-day API responses for this month, for recording test fixtures.
fn fetch(fixture: Option<&str>) -> Result<(), String> {
    let token = token::load()?;
    let user: Value = raw_get(&token, "/user")?;
    let login = user["login"]
        .as_str()
        .ok_or("no login in /user response")?
        .to_string();

    let now = OffsetDateTime::now_utc();
    let (year, month) = (now.year(), u8::from(now.month()));
    let mut days = serde_json::Map::new();
    let mut total = 0.0;
    for day in 1..=now.day() {
        let path = format!(
            "/users/{login}/settings/billing/premium_request/usage?year={year}&month={month}&day={day}"
        );
        let raw = raw_get(&token, &path)?;
        let gross = parse_day(&raw);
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

fn raw_get(token: &str, path: &str) -> Result<Value, String> {
    let mut resp = ureq::get(format!("https://api.github.com{path}"))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "copilot-meter")
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body: Value = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    if status != 200 {
        return Err(format!(
            "GET {path} -> HTTP {status}: {}",
            body["message"].as_str().unwrap_or("")
        ));
    }
    Ok(body)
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
