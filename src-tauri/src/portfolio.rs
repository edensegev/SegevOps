use super::{db, read_token};
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;
use tauri::AppHandle;
use std::time::Duration;

pub fn init(conn: &Connection) -> Result<(), String> {
    conn.execute_batch("PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS project_metadata (
            project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
            business TEXT NOT NULL DEFAULT '',
            domain TEXT NOT NULL DEFAULT '',
            lovable_url TEXT NOT NULL DEFAULT '',
            local_folder TEXT NOT NULL DEFAULT ''
        );").map_err(|_| "Cannot initialize project metadata".to_string())
}

fn clean(value: String, max: usize) -> Result<String, String> {
    let s = value.trim();
    if s.chars().count() > max || s.chars().any(char::is_control) { return Err("Invalid or excessively long field".into()); }
    Ok(s.to_string())
}
fn https_url(s: &str) -> bool {
    reqwest::Url::parse(s).map(|u| u.scheme()=="https" && u.host_str().is_some() && u.username().is_empty() && u.password().is_none() && u.port().is_none()).unwrap_or(false)
}
#[tauri::command]
pub fn save_metadata(app: AppHandle, id: i64, business: String, domain: String, lovable_url: String, local_folder: String) -> Result<(), String> {
    let business=clean(business,80)?;
    let domain=clean(domain,253)?.to_ascii_lowercase();
    let lovable_url=clean(lovable_url,500)?;
    let local_folder=clean(local_folder,1024)?;
    if !domain.is_empty() && (!domain.contains('.') || domain.split('.').any(|p| p.is_empty() || p.len()>63 || p.starts_with('-') || p.ends_with('-') || !p.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'-'))) {
        return Err("Enter a domain name only, without https:// or a path".into());
    }
    if !lovable_url.is_empty() && !https_url(&lovable_url) { return Err("Enter a valid HTTPS project URL".into()); }
    let conn=db(&app)?;
    conn.execute("INSERT INTO project_metadata(project_id,business,domain,lovable_url,local_folder) VALUES (?1,?2,?3,?4,?5)
        ON CONFLICT(project_id) DO UPDATE SET business=excluded.business,domain=excluded.domain,lovable_url=excluded.lovable_url,local_folder=excluded.local_folder",
        params![id,business,domain,lovable_url,local_folder]).map_err(|_| "Cannot save project mapping".to_string())?;
    Ok(())
}

#[derive(Serialize)]
pub struct DetailItem { title:String, subtitle:String }
#[derive(Serialize)]
pub struct DetailSection { label:String, items:Vec<DetailItem>, error:Option<String> }

fn string(v:&Value, key:&str)->String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }
fn nested(v:&Value, path:&str)->String { v.pointer(path).and_then(Value::as_str).unwrap_or("").to_string() }
fn first_line(s:String)->String { s.lines().next().unwrap_or("").chars().take(180).collect() }
async fn section(client:&reqwest::Client, token:&str, owner:&str, repo:&str, label:&str, endpoint:&str)->DetailSection {
    let mut result=DetailSection{label:label.into(),items:Vec::new(),error:None};
    let mut url=reqwest::Url::parse("https://api.github.com/").expect("constant URL");
    if let Ok(mut segments)=url.path_segments_mut() { segments.pop_if_empty().extend(["repos",owner,repo,endpoint]); }
    let response=client.get(url).query(&[("per_page","10"),("state","open")]).bearer_auth(token)
        .header("Accept","application/vnd.github+json").header("X-GitHub-Api-Version","2022-11-28").send().await;
    let data=match response {
        Ok(r) if r.status().is_success()=>r.json::<Vec<Value>>().await,
        Ok(r)=>{result.error=Some(format!("GitHub HTTP {} — check read permissions or repository state",r.status().as_u16()));return result;},
        Err(_)=>{result.error=Some("GitHub request failed".into());return result;}
    };
    match data {
        Ok(rows)=>for v in rows {
            let item=match endpoint {
                "commits"=>DetailItem{title:first_line(nested(&v,"/commit/message")),subtitle:format!("{} · {}",string(&v,"sha").chars().take(7).collect::<String>(),nested(&v,"/commit/author/date"))},
                "branches"=>DetailItem{title:string(&v,"name"),subtitle:if v.get("protected").and_then(Value::as_bool)==Some(true) {"Protected branch".into()}else{"Branch".into()}},
                "issues" if v.get("pull_request").is_some()=>continue,
                _=>DetailItem{title:format!("#{} {}",v.get("number").and_then(Value::as_i64).unwrap_or(0),first_line(string(&v,"title"))),subtitle:format!("{} · {}",string(&v,"state"),string(&v,"updated_at"))}
            };
            result.items.push(item);
        },
        Err(_)=>result.error=Some("Cannot decode GitHub response".into())
    }
    result
}
#[tauri::command]
pub async fn github_detail(app:AppHandle,id:i64)->Result<Vec<DetailSection>,String>{
    let full_name:String={
        let conn=db(&app)?;
        conn.query_row("SELECT name FROM projects WHERE id=?1 AND source='GitHub'",[id],|r|r.get(0)).map_err(|_|"Select an imported GitHub repository".to_string())?
    };
    let (owner,repo)=full_name.split_once('/').ok_or("Invalid repository name")?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {return Err("Invalid repository name".into());}
    let token=read_token()?;
    let client=reqwest::Client::builder().timeout(Duration::from_secs(15)).redirect(reqwest::redirect::Policy::none()).user_agent("SegevOps/0.1").build().map_err(|_|"Cannot create GitHub client".to_string())?;
    let mut result=Vec::new();
    for (label,endpoint) in [("Recent commits","commits"),("Branches","branches"),("Open issues (first page)","issues"),("Open pull requests","pulls")] {
        result.push(section(&client,&token,owner,repo,label,endpoint).await);
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn metadata_schema_is_idempotent() {
        let conn=Connection::open_in_memory().unwrap();
        conn.execute("CREATE TABLE projects(id INTEGER PRIMARY KEY)",[]).unwrap();
        init(&conn).unwrap();init(&conn).unwrap();
        assert!(conn.execute("INSERT INTO project_metadata(project_id) VALUES (99)",[]).is_err());
    }
    #[test] fn link_validation() {assert!(https_url("https://example.com/project"));assert!(!https_url("http://example.com"));assert!(!https_url("https://user:secret@example.com"));}
}
