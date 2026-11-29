use super::db;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize,Serialize};
use tauri::AppHandle;

pub fn init(conn:&Connection)->Result<(),String>{
 conn.execute_batch("CREATE TABLE IF NOT EXISTS business_metrics (
 business TEXT NOT NULL, metric TEXT NOT NULL, period_start TEXT NOT NULL, period_end TEXT NOT NULL,
 currency TEXT NOT NULL DEFAULT '', value INTEGER NOT NULL CHECK(value>=0), source TEXT NOT NULL,
 imported_at INTEGER NOT NULL DEFAULT (unixepoch()),
 PRIMARY KEY(business,metric,period_start,period_end,currency)
 );").map_err(|_|"Cannot initialize business metrics".to_string())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {name:String,repository:Option<String>,business:String,lovable_url:Option<String>}
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Metric {business:String,metric:String,period_start:String,period_end:String,currency:Option<String>,value:i64,source:String}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {version:u32,#[serde(default)] mappings:Vec<Mapping>,#[serde(default)] metrics:Vec<Metric>}
#[derive(Serialize)]
pub struct Report {mappings:usize,metrics:usize,skipped:Vec<String>}
fn valid(s:&str,max:usize)->bool{!s.trim().is_empty()&&s.chars().count()<=max&&!s.chars().any(char::is_control)}
fn valid_url(s:&str)->bool{reqwest::Url::parse(s).map(|u|u.scheme()=="https"&&u.host_str()==Some("lovable.dev")&&u.path().starts_with("/projects/")&&u.path().len()>10&&u.username().is_empty()&&u.password().is_none()&&u.port().is_none()&&u.query().is_none()&&u.fragment().is_none()).unwrap_or(false)}
fn date(s:&str)->bool{chrono::NaiveDate::parse_from_str(s,"%Y-%m-%d").map(|d|d.format("%Y-%m-%d").to_string()==s).unwrap_or(false)}
fn merge(conn:&mut Connection,s:Snapshot)->Result<Report,String>{
 if s.version!=1||s.mappings.len()>500||s.metrics.len()>2000{return Err("Unsupported snapshot version or record limit".into());}
 let tx=conn.transaction().map_err(|_|"Cannot start local import")?;
 let mut report=Report{mappings:0,metrics:0,skipped:Vec::new()};
 for m in s.mappings{
  let name=m.name.trim();let group=m.business.trim();let url=m.lovable_url.as_deref().unwrap_or("");
  if !valid(name,80)||!valid(group,80)||(!url.is_empty()&&!valid_url(url)){return Err("Invalid project mapping".into());}
  let id=if let Some(repo)=m.repository.as_deref(){
   tx.query_row("SELECT id FROM projects WHERE source='GitHub' AND name=?1 COLLATE NOCASE",[repo],|r|r.get::<_,i64>(0)).optional().map_err(|_|"Cannot match repository")?
  }else if !url.is_empty(){
   let existing=tx.query_row("SELECT project_id FROM project_metadata WHERE lovable_url=?1 ORDER BY project_id LIMIT 1",[url],|r|r.get::<_,i64>(0)).optional().map_err(|_|"Cannot find Lovable project")?;
   match existing{Some(id)=>Some(id),None=>{
    tx.execute("INSERT INTO projects(name,source,status) VALUES(?1,'Local','Planning')",[name]).map_err(|_|"Cannot create local project")?;Some(tx.last_insert_rowid())
   }}
  }else{None};
  let Some(id)=id else{report.skipped.push(format!("{}: import GitHub repository first",name));continue;};
  let existing=tx.query_row("SELECT business,lovable_url FROM project_metadata WHERE project_id=?1",[id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(|_|"Cannot read mapping")?;
  if let Some((old_group,old_url))=&existing{
   if (!old_group.is_empty()&&old_group!=group)||(!url.is_empty()&&!old_url.is_empty()&&old_url!=url){report.skipped.push(format!("{}: existing mapping retained",name));continue;}
  }
  tx.execute("INSERT INTO project_metadata(project_id,business,lovable_url) VALUES(?1,?2,?3) ON CONFLICT(project_id) DO UPDATE SET business=CASE WHEN project_metadata.business='' THEN excluded.business ELSE project_metadata.business END,lovable_url=CASE WHEN project_metadata.lovable_url='' THEN excluded.lovable_url ELSE project_metadata.lovable_url END",params![id,group,url]).map_err(|_|"Cannot save mapping")?;
  report.mappings+=1;
 }
 for m in s.metrics{
  let currency=m.currency.as_deref().unwrap_or("");
  let monetary=matches!(m.metric.as_str(),"revenue_minor"|"mrr_minor");
  if !valid(&m.business,80)||!valid(&m.source,100)||!date(&m.period_start)||!date(&m.period_end)||m.period_start>m.period_end||m.value<0||m.value>9_000_000_000_000_000||!matches!(m.metric.as_str(),"users"|"paid_users"|"new_users"|"visitors"|"pageviews"|"revenue_minor"|"mrr_minor")||(monetary&&!(currency.len()==3&&currency.bytes().all(|b|b.is_ascii_uppercase())))||(!monetary&&!currency.is_empty()){return Err("Invalid metric, date range, source or currency".into());}
  let n:i64=tx.query_row("SELECT count(*) FROM projects p LEFT JOIN project_metadata m ON m.project_id=p.id WHERE coalesce(nullif(m.business,''),p.name)=?1",[&m.business],|r|r.get(0)).map_err(|_|"Cannot verify business group")?;
  if n==0{report.skipped.push(format!("{}: no matching business group for {}",m.business,m.metric));continue;}
  tx.execute("INSERT INTO business_metrics(business,metric,period_start,period_end,currency,value,source) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(business,metric,period_start,period_end,currency) DO UPDATE SET value=excluded.value,source=excluded.source,imported_at=unixepoch()",params![m.business,m.metric,m.period_start,m.period_end,currency,m.value,m.source]).map_err(|_|"Cannot save metric")?;
  report.metrics+=1;
 }
 tx.commit().map_err(|_|"Cannot commit snapshot")?;Ok(report)
}
#[tauri::command]
pub fn import_business_snapshot(app:AppHandle,json:String)->Result<Report,String>{
 if json.len()>1_000_000{return Err("Snapshot too large".into());}
 let snapshot:Snapshot=serde_json::from_str(&json).map_err(|_|"Invalid snapshot JSON. Use the documented version 1 format.")?;
 merge(&mut db(&app)?,snapshot)
}
#[tauri::command]
pub fn list_business_metrics(app:AppHandle)->Result<Vec<Metric>,String>{
 let conn=db(&app)?;
 let mut stmt=conn.prepare("SELECT business,metric,period_start,period_end,nullif(currency,''),value,source FROM business_metrics ORDER BY business,period_end DESC,metric").map_err(|_|"Cannot read metrics")?;
 let rows=stmt.query_map([],|r|Ok(Metric{business:r.get(0)?,metric:r.get(1)?,period_start:r.get(2)?,period_end:r.get(3)?,currency:r.get(4)?,value:r.get(5)?,source:r.get(6)?})).map_err(|_|"Cannot list metrics")?;
 rows.collect::<Result<Vec<_>,_>>().map_err(|_|"Cannot decode metrics".into())
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn validation(){assert!(valid_url("https://lovable.dev/projects/example"));assert!(!valid_url("https://lovable.dev.evil.example/projects/example"));assert!(date("2026-11-28"));assert!(!date("2026-02-30"));}
 #[test]fn migration(){let c=Connection::open_in_memory().unwrap();init(&c).unwrap();init(&c).unwrap();}
}
