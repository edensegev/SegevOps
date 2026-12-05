#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::{params, Connection};
mod portfolio;
mod domains;
mod launcher;
mod business;
mod live;
mod google;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use std::time::Duration;

#[derive(Debug, Serialize)]
struct Project {
    id: i64,
    name: String,
    source: String,
    status: String,
    repository_url: Option<String>,
    updated_at: Option<String>,
    business: Option<String>,
    domain: Option<String>,
    lovable_url: Option<String>,
    local_folder: Option<String>,
}
#[derive(Deserialize)]
struct GithubRepo {
    id: i64,
    full_name: String,
    html_url: String,
    updated_at: Option<String>,
    archived: bool,
}
#[derive(Serialize)]
struct SyncResult { imported: usize, truncated: bool }

fn db(app: &AppHandle) -> Result<Connection, String> {
    let dir = app.path().app_data_dir().map_err(|_| "App data directory unavailable".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|_| "Cannot create app data directory".to_string())?;
    let conn = Connection::open(dir.join("segevops.sqlite3")).map_err(|_| "Cannot open local database".to_string())?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(|_| "Database timeout setup failed".to_string())?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS projects (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        source TEXT NOT NULL DEFAULT 'Local',
        status TEXT NOT NULL DEFAULT 'Planning',
        github_id INTEGER UNIQUE,
        repository_url TEXT,
        updated_at TEXT
    );").map_err(|_| "Cannot initialize local database".to_string())?;
    portfolio::init(&conn)?;
    domains::init(&conn)?;
    business::init(&conn)?;
    live::init(&conn)?;
    Ok(conn)
}
#[tauri::command]
fn list_projects(app: AppHandle) -> Result<Vec<Project>, String> {
    let conn = db(&app)?;
    let mut stmt = conn.prepare("SELECT p.id,p.name,p.source,p.status,p.repository_url,p.updated_at,m.business,m.domain,m.lovable_url,m.local_folder FROM projects p LEFT JOIN project_metadata m ON p.id=m.project_id ORDER BY p.name COLLATE NOCASE").map_err(|_| "Cannot read projects".to_string())?;
    let rows = stmt.query_map([], |r| Ok(Project { id:r.get(0)?, name:r.get(1)?, source:r.get(2)?, status:r.get(3)?, repository_url:r.get(4)?, updated_at:r.get(5)?, business:r.get(6)?, domain:r.get(7)?, lovable_url:r.get(8)?, local_folder:r.get(9)? })).map_err(|_| "Cannot read project records".to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|_| "Cannot decode project records".to_string())
}
#[tauri::command]
fn add_project(app: AppHandle, name: String) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 { return Err("Enter a project name of 1–80 characters".into()); }
    db(&app)?.execute("INSERT INTO projects(name) VALUES (?1)", params![name]).map_err(|_| "Cannot save project".to_string())?;
    Ok(())
}
#[cfg(windows)]
fn credential() -> Result<keyring::Entry, String> {
    keyring::Entry::new("SegevOps", "GitHub-readonly").map_err(|_| "Windows credential store unavailable".to_string())
}
#[tauri::command]
fn github_has_credential() -> Result<bool, String> {
    #[cfg(windows)] { match credential()?.get_password() {
        Ok(_) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(_) => Err("Cannot read Windows credential store".into())
    }}
    #[cfg(not(windows))] { Ok(false) }
}
#[tauri::command]
fn github_save_credential(token: String) -> Result<(), String> {
    let token = token.trim();
    if !token.starts_with("github_pat_") || token.len() > 1024 { return Err("Use a fine-grained GitHub personal access token".into()); }
    #[cfg(windows)] { credential()?.set_password(token).map_err(|_| "Cannot store credential in Windows Credential Manager".to_string()) }
    #[cfg(not(windows))] { Err("Credential storage is supported only on Windows in this build".into()) }
}
#[tauri::command]
fn github_disconnect() -> Result<(), String> {
    #[cfg(windows)] { match credential()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("Cannot remove GitHub credential".into())
    }}
    #[cfg(not(windows))] { Ok(()) }
}
#[cfg(windows)]
fn read_token() -> Result<String, String> { credential()?.get_password().map_err(|_| "Save a GitHub credential first".to_string()) }
#[cfg(not(windows))]
fn read_token() -> Result<String, String> { Err("GitHub credential storage is Windows-only in this build".into()) }

#[tauri::command]
async fn github_sync(app: AppHandle) -> Result<SyncResult, String> {
    let token = read_token()?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("SegevOps/0.1")
        .build().map_err(|_| "Cannot initialize GitHub client".to_string())?;
    let mut repos = Vec::new();
    let mut truncated = false;
    for page in 1..=10 {
        let response = client.get("https://api.github.com/user/repos")
            .query(&[("per_page","100"),("page",&page.to_string()),("affiliation","owner,collaborator,organization_member")])
            .bearer_auth(&token)
            .header("Accept","application/vnd.github+json")
            .header("X-GitHub-Api-Version","2022-11-28")
            .send().await.map_err(|_| "GitHub connection failed".to_string())?;
        if !response.status().is_success() { return Err(format!("GitHub returned HTTP {}. Check token access or rate limits.", response.status().as_u16())); }
        let batch: Vec<GithubRepo> = response.json().await.map_err(|_| "Cannot decode GitHub response".to_string())?;
        let done = batch.len() < 100;
        repos.extend(batch);
        if done { break; }
        if page == 10 { truncated = true; }
    }
    let count = repos.len();
    let mut conn = db(&app)?;
    let tx = conn.transaction().map_err(|_| "Cannot start local import".to_string())?;
    for repo in repos {
        tx.execute("INSERT INTO projects(name,source,status,github_id,repository_url,updated_at) VALUES (?1,'GitHub',?2,?3,?4,?5)
          ON CONFLICT(github_id) DO UPDATE SET name=excluded.name, repository_url=excluded.repository_url, updated_at=excluded.updated_at, status=excluded.status",
          params![repo.full_name, if repo.archived {"Archived"} else {"Imported"},repo.id,repo.html_url,repo.updated_at]).map_err(|_| "Cannot import repository".to_string())?;
    }
    tx.commit().map_err(|_| "Cannot commit local import".to_string())?;
    Ok(SyncResult { imported:count, truncated })
}
fn main() {
    tauri::Builder::default()
        .manage(google::GoogleState::default())
        .invoke_handler(tauri::generate_handler![list_projects,add_project,github_has_credential,github_save_credential,github_disconnect,github_sync,portfolio::save_metadata,portfolio::github_detail,domains::list_domains,domains::save_renewal,domains::check_domain,launcher::launch_project,launcher::open_project_link,google::google_status,google::google_connect,google::google_disconnect,google::google_mail,google::google_calendar,business::import_business_snapshot,business::list_business_metrics,live::save_live_connection,live::remove_live_connection,live::list_live_connections,live::sync_live_connection,live::list_portfolio_connections])
        .run(tauri::generate_context!())
        .expect("SegevOps failed to start");
}
