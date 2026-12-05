use super::db;
use chrono::{Duration as Days,Utc};
use rusqlite::{params,Connection,OptionalExtension};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::BTreeMap,time::Duration};
use tauri::AppHandle;

pub fn init(c:&Connection)->Result<(),String>{
 c.execute_batch("CREATE TABLE IF NOT EXISTS live_connections (
 business TEXT NOT NULL, provider TEXT NOT NULL, project_ref TEXT NOT NULL DEFAULT '',
 last_success TEXT, last_error TEXT, snapshot TEXT, PRIMARY KEY(business,provider)
 );").map_err(|_|"Cannot initialize live metrics".into())
}
#[derive(Serialize,Deserialize,Clone)]
pub struct Figure{label:String,value:i64,currency:Option<String>}
#[derive(Serialize,Deserialize)]
pub struct Reading{period:String,figures:Vec<Figure>}
#[derive(Serialize)]
pub struct ConnectionInfo{provider:String,project_ref:String,last_success:Option<String>,last_error:Option<String>,reading:Option<Reading>,credential_saved:bool}
fn provider_ok(p:&str)->bool{matches!(p,"supabase"|"stripe")}
fn ref_ok(r:&str)->bool{r.len()==20&&r.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit())}
fn secret_ok(p:&str,s:&str)->bool{match p{"supabase"=>s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()),"stripe"=>s.starts_with("rk_live_")&&s.len()>20&&s.len()<=512&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'),_=>false}}
fn check_group(c:&Connection,g:&str)->Result<(),String>{
 if g.is_empty()||g.chars().count()>200{return Err("Choose a business group first".into());}
 let n:i64=c.query_row("SELECT count(*) FROM projects p LEFT JOIN project_metadata m ON p.id=m.project_id WHERE coalesce(nullif(m.business,''),p.name)=?1",[g],|r|r.get(0)).map_err(|_|"Cannot verify business group")?;
 if n==0{Err("Unknown business group".into())}else{Ok(())}
}
#[cfg(windows)]
fn entry(g:&str,p:&str)->Result<keyring::Entry,String>{
 let id=format!("{:x}",Sha256::digest(format!("{p}\0{g}").as_bytes()));
 keyring::Entry::new("SegevOps-live-metrics",&id).map_err(|_|"Windows Credential Manager unavailable".into())
}
#[cfg(windows)]
fn get_secret(g:&str,p:&str)->Result<String,String>{entry(g,p)?.get_password().map_err(|_|"Save the reporting credential first".into())}
#[cfg(not(windows))]
fn get_secret(_g:&str,_p:&str)->Result<String,String>{Err("Windows only".into())}
#[cfg(windows)]
fn store_secret(g:&str,p:&str,s:&str)->Result<(),String>{entry(g,p)?.set_password(s).map_err(|_|"Cannot store reporting credential".into())}
#[cfg(not(windows))]
fn store_secret(_g:&str,_p:&str,_s:&str)->Result<(),String>{Err("Windows only".into())}
#[cfg(windows)]
fn clear_secret(g:&str,p:&str)->Result<(),String>{match entry(g,p)?.delete_credential(){Ok(())|Err(keyring::Error::NoEntry)=>Ok(()),Err(_)=>Err("Cannot remove reporting credential".into())}}
#[cfg(not(windows))]
fn clear_secret(_g:&str,_p:&str)->Result<(),String>{Err("Windows only".into())}
#[tauri::command]
pub fn save_live_connection(app:AppHandle,business:String,provider:String,project_ref:String,secret:String,dedicated_account:bool)->Result<(),String>{
 let c=db(&app)?;check_group(&c,&business)?;
 if !provider_ok(&provider)||!secret_ok(&provider,&secret){return Err("Use a dedicated 64-character hex reporting token or a live restricted Stripe key".into());}
 if provider=="supabase"&&!ref_ok(&project_ref){return Err("Enter the 20-character Supabase project reference".into());}
 if provider=="stripe"&&!dedicated_account{return Err("Only connect a Stripe account dedicated to this business; shared accounts require product-level attribution".into());}
 // Do not retain an old snapshot when changing the connection.
 store_secret(&business,&provider,&secret)?;
 let r=if provider=="stripe"{""}else{project_ref.as_str()};
 c.execute("INSERT INTO live_connections(business,provider,project_ref) VALUES(?1,?2,?3) ON CONFLICT(business,provider) DO UPDATE SET project_ref=excluded.project_ref,last_success=NULL,last_error=NULL,snapshot=NULL",params![business,provider,r]).map_err(|_|"Cannot save connection configuration")?;
 Ok(())
}
#[tauri::command]
pub fn remove_live_connection(app:AppHandle,business:String,provider:String)->Result<(),String>{
 if !provider_ok(&provider){return Err("Unknown provider".into());}
 let c=db(&app)?;check_group(&c,&business)?;clear_secret(&business,&provider)?;
 c.execute("DELETE FROM live_connections WHERE business=?1 AND provider=?2",params![business,provider]).map_err(|_|"Cannot remove configuration")?;
 Ok(())
}
#[tauri::command]
pub fn list_live_connections(app:AppHandle,business:String)->Result<Vec<ConnectionInfo>,String>{
 let c=db(&app)?;check_group(&c,&business)?;
 let mut q=c.prepare("SELECT provider,project_ref,last_success,last_error,snapshot FROM live_connections WHERE business=?1 ORDER BY provider").map_err(|_|"Cannot load connections")?;
 let rows=q.query_map([&business],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,Option<String>>(4)?))).map_err(|_|"Cannot read connections")?;
 let mut result=Vec::new();
 for row in rows{let (provider,project_ref,last_success,last_error,raw)=row.map_err(|_|"Cannot decode connection")?;
 let reading=raw.and_then(|s|serde_json::from_str::<Reading>(&s).ok());let credential_saved=get_secret(&business,&provider).is_ok();
 result.push(ConnectionInfo{provider,project_ref,last_success,last_error,reading,credential_saved});}
 Ok(result)
}
fn client()->Result<reqwest::Client,String>{
 reqwest::Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).user_agent("SegevOps/0.1").build().map_err(|_|"Cannot initialize HTTPS client".into())
}
async fn json<T:serde::de::DeserializeOwned>(r:reqwest::RequestBuilder)->Result<T,String>{
 let mut res=r.send().await.map_err(|_|"Connection failed or timed out".to_string())?;
 if !res.status().is_success(){return Err(format!("Provider returned HTTP {}. Check permissions and setup.",res.status().as_u16()));}
 let mut bytes=Vec::new();
 while let Some(chunk)=res.chunk().await.map_err(|_|"Provider response interrupted")?{
 if bytes.len()+chunk.len()>2_000_000{return Err("Provider response exceeded safety limit".into());}bytes.extend_from_slice(&chunk);}
 serde_json::from_slice(&bytes).map_err(|_|"Unexpected provider response schema".into())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Counts{version:u32,as_of:String,registered_users:i64,paid_users:Option<i64>}
fn counts_reading(v:Counts)->Result<Reading,String>{
 let at=chrono::DateTime::parse_from_rfc3339(&v.as_of).map_err(|_|"Invalid reporting timestamp")?;
 let age=Utc::now().signed_duration_since(at.with_timezone(&Utc)).num_seconds();
 if v.version!=1||age>900||age< -120||v.registered_users<0||v.registered_users>1_000_000_000||v.paid_users.is_some_and(|n|n<0||n>v.registered_users){return Err("Invalid or stale aggregate counts".into());}
 let mut figures=vec![Figure{label:"Registered accounts".into(),value:v.registered_users,currency:None}];
 if let Some(n)=v.paid_users{figures.push(Figure{label:"Paying users".into(),value:n,currency:None});}
 Ok(Reading{period:format!("As of {}",at.to_rfc3339()),figures})
}
async fn supabase(r:&str,s:&str)->Result<Reading,String>{
 if !ref_ok(r)||!secret_ok("supabase",s){return Err("Invalid reporting configuration".into());}
 let response:Counts=json(client()?.get(format!("https://{r}.supabase.co/functions/v1/segevops-metrics")).header("X-SegevOps-Token",s)).await?;
 counts_reading(response)
}
#[derive(Deserialize)]
struct BalanceRow{id:String,amount:i64,currency:String,reporting_category:String}
#[derive(Deserialize)]
struct BalancePage{data:Vec<BalanceRow>,has_more:bool}
async fn stripe(s:&str)->Result<Reading,String>{
 if !secret_ok("stripe",s){return Err("Use a restricted live Stripe API key".into());}
 let c=client()?;let today=Utc::now().date_naive();let first=today-Days::days(30);
 let from=first.and_hms_opt(0,0,0).unwrap().and_utc().timestamp().to_string();
 let until=today.and_hms_opt(0,0,0).unwrap().and_utc().timestamp().to_string();
 let mut cursor=String::new();let mut totals:BTreeMap<String,i64>=BTreeMap::new();
 for _ in 0..25{
 let mut request=c.get("https://api.stripe.com/v1/balance_transactions").bearer_auth(s).query(&[("limit","100"),("created[gte]",from.as_str()),("created[lt]",until.as_str())]);
 if !cursor.is_empty(){request=request.query(&[("starting_after",cursor.as_str())]);}
 let page:BalancePage=json(request).await?;
 for row in &page.data{
 if !matches!(row.reporting_category.as_str(),"charge"|"refund"){continue;}
 if row.currency.len()!=3||!row.currency.bytes().all(|b|b.is_ascii_lowercase()){return Err("Unexpected Stripe currency".into());}
 let total=totals.entry(row.currency.to_uppercase()).or_default();*total=total.checked_add(row.amount).ok_or("Payment total overflow")?;
 }
 if !page.has_more{
 let figures=totals.into_iter().map(|(currency,value)|Figure{label:"Stripe charges less refunds (before fees)".into(),value,currency:Some(currency)}).collect();
 return Ok(Reading{period:format!("{} to {} UTC inclusive; dedicated Stripe account; charge/refund balance categories only",first,today-Days::days(1)),figures});}
 let next=page.data.last().ok_or("Invalid Stripe pagination")?.id.clone();if next==cursor{return Err("Stripe pagination stalled".into());}cursor=next;
 }
 Err("More than 2,500 balance transactions; no partial total saved".into())
}
#[tauri::command]
pub async fn sync_live_connection(app:AppHandle,business:String,provider:String)->Result<(),String>{
 if !provider_ok(&provider){return Err("Unknown provider".into());}
 let project_ref={
 let c=db(&app)?;check_group(&c,&business)?;
 c.query_row("SELECT project_ref FROM live_connections WHERE business=?1 AND provider=?2",params![business,provider],|r|r.get::<_,String>(0)).optional().map_err(|_|"Cannot read connection")?.ok_or("Configure the connection first")?
 };
 let result=match get_secret(&business,&provider){Ok(s)=>if provider=="supabase"{supabase(&project_ref,&s).await}else{stripe(&s).await},Err(e)=>Err(e)};
 let c=db(&app)?;
 match result{
 Ok(reading)=>{let snapshot=serde_json::to_string(&reading).map_err(|_|"Cannot encode aggregate result")?;
 c.execute("UPDATE live_connections SET last_success=?1,last_error=NULL,snapshot=?2 WHERE business=?3 AND provider=?4",params![Utc::now().to_rfc3339(),snapshot,business,provider]).map_err(|_|"Cannot save reporting result")?;Ok(())}
 Err(e)=>{c.execute("UPDATE live_connections SET last_error=?1 WHERE business=?2 AND provider=?3",params![e,business,provider]).map_err(|_|"Cannot save connection error")?;Err(e)}
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn schema(){let c=Connection::open_in_memory().unwrap();init(&c).unwrap();init(&c).unwrap();}
 #[test]fn credential_validation(){assert!(ref_ok("abcdefghijklmnopqrst"));assert!(!ref_ok("https://example.com"));assert!(secret_ok("supabase",&"a".repeat(64)));assert!(!secret_ok("stripe","sk_live_secret"));assert!(!secret_ok("stripe","rk_test_exampleexampleexample"));}
 #[test]fn aggregate_validation(){let now=Utc::now().to_rfc3339();assert!(counts_reading(Counts{version:1,as_of:now.clone(),registered_users:5,paid_users:Some(6)}).is_err());let r=counts_reading(Counts{version:1,as_of:now,registered_users:5,paid_users:None}).unwrap();assert_eq!(r.figures.len(),1);}
}

#[derive(Serialize)]
pub struct PortfolioConnections{business:String,connections:Vec<ConnectionInfo>}
#[tauri::command]
pub fn list_portfolio_connections(app:AppHandle)->Result<Vec<PortfolioConnections>,String>{
 let groups={
  let c=db(&app)?;
  let mut q=c.prepare("SELECT DISTINCT l.business FROM live_connections l WHERE EXISTS (SELECT 1 FROM projects p LEFT JOIN project_metadata m ON p.id=m.project_id WHERE coalesce(nullif(m.business,''),p.name)=l.business) ORDER BY l.business").map_err(|_|"Cannot load portfolio groups")?;
  let rows=q.query_map([],|r|r.get::<_,String>(0)).map_err(|_|"Cannot read portfolio groups")?;
  rows.collect::<Result<Vec<_>,_>>().map_err(|_|"Cannot decode portfolio groups")?
 };
 let mut result=Vec::new();
 for business in groups{
  let connections=list_live_connections(app.clone(),business.clone())?;
  result.push(PortfolioConnections{business,connections});
 }
 Ok(result)
}
