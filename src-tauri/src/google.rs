use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{rngs::OsRng,RngCore};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::{sync::Mutex,time::{Duration,Instant}};
use tauri::State;
use tokio::{io::{AsyncReadExt,AsyncWriteExt},net::TcpListener};
const SCOPES:&str="https://www.googleapis.com/auth/gmail.metadata https://www.googleapis.com/auth/calendar.events.readonly";
struct Session { token:String, expires:Instant }
#[derive(Default)]
pub struct GoogleState(Mutex<Option<Session>>);
fn random()->String {let mut bytes=[0u8;32];OsRng.fill_bytes(&mut bytes);URL_SAFE_NO_PAD.encode(bytes)}
fn client()->Result<reqwest::Client,String>{reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(15)).build().map_err(|_|"Cannot initialize Google client".into())}
fn token(state:&GoogleState)->Result<String,String>{
 let mut guard=state.0.lock().map_err(|_|"Google session unavailable")?;
 if guard.as_ref().is_some_and(|s|s.expires<=Instant::now()){*guard=None;}
 Ok(guard.as_ref().ok_or("Google session expired or disconnected. Sign in again.")?.token.clone())
}
#[tauri::command]
pub fn google_status(state:State<'_,GoogleState>)->bool {token(&state).is_ok()}
#[tauri::command]
pub fn google_disconnect(state:State<'_,GoogleState>)->Result<(),String>{*state.0.lock().map_err(|_|"Google session unavailable")?=None;Ok(())}
#[tauri::command]
pub async fn google_connect(state:State<'_,GoogleState>,client_id:String,client_secret:String)->Result<(),String>{
 let id=client_id.trim();let secret=client_secret.trim();
 if !id.ends_with(".apps.googleusercontent.com")||id.len()>300||secret.is_empty()||secret.len()>500{return Err("Use credentials from a Google Desktop OAuth client".into());}
 let listener=TcpListener::bind(("127.0.0.1",0)).await.map_err(|_|"Cannot open local callback")?;
 let redirect=format!("http://127.0.0.1:{}/callback",listener.local_addr().map_err(|_|"Cannot read callback port")?.port());
 let verifier=random();let csrf=random();let challenge=URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
 let mut auth=reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").map_err(|_|"Invalid authorization URL")?;
 auth.query_pairs_mut().append_pair("client_id",id).append_pair("redirect_uri",&redirect).append_pair("response_type","code").append_pair("scope",SCOPES).append_pair("state",&csrf).append_pair("code_challenge",&challenge).append_pair("code_challenge_method","S256").append_pair("access_type","online").append_pair("prompt","select_account consent");
 open::that(auth.as_str()).map_err(|_|"Cannot open system browser")?;
 let code=tokio::time::timeout(Duration::from_secs(180),async {
  loop {
   let (mut socket,_)=listener.accept().await.map_err(|_|"OAuth callback failed".to_string())?;
   let req=tokio::time::timeout(Duration::from_secs(5),async {
    let mut data=Vec::new();let mut buf=[0u8;1024];
    loop {let n=socket.read(&mut buf).await.ok()?;if n==0{return None;}data.extend_from_slice(&buf[..n]);if data.len()>8192{return None;}if data.windows(4).any(|x|x==b"\r\n\r\n"){break;}}
    String::from_utf8(data).ok()
   }).await.ok().flatten();
   let parsed=req.as_deref().and_then(|s|s.lines().next()).and_then(|s|s.strip_prefix("GET ")).and_then(|s|s.split_whitespace().next()).filter(|s|s.starts_with("/callback?")).and_then(|s|reqwest::Url::parse(&format!("http://127.0.0.1{s}")).ok());
   let query=parsed.as_ref().filter(|u|u.path()=="/callback").map(|u|u.query_pairs().into_owned().collect::<std::collections::HashMap<_,_>>());
   let valid=query.as_ref().is_some_and(|q|q.get("state")==Some(&csrf));
   let body=if valid{"Return to SegevOps to finish sign-in."}else{"Invalid callback."};
   let status=if valid{"200 OK"}else{"400 Bad Request"};
   let reply=format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len());
   let _=tokio::time::timeout(Duration::from_secs(2),socket.write_all(reply.as_bytes())).await;
   if valid{return query.and_then(|q|q.get("code").cloned()).ok_or("Sign-in declined or missing code".to_string());}
  }
 }).await.map_err(|_|"Google sign-in timed out")??;
 let response=client()?.post("https://oauth2.googleapis.com/token").form(&[("client_id",id),("client_secret",secret),("code",&code),("code_verifier",&verifier),("grant_type","authorization_code"),("redirect_uri",&redirect)]).send().await.map_err(|_|"Token exchange failed")?;
 if !response.status().is_success(){return Err(format!("Google token exchange HTTP {}",response.status().as_u16()));}
 let json:Value=response.json().await.map_err(|_|"Cannot decode token")?;
 let granted=json.get("scope").and_then(Value::as_str).unwrap_or("");
 if !SCOPES.split_whitespace().all(|s|granted.split_whitespace().any(|g|g==s)){return Err("Required read-only scopes not granted".into());}
 let token=json.get("access_token").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("Missing access token")?.to_owned();
 let ttl=json.get("expires_in").and_then(Value::as_u64).unwrap_or(0).min(3600);
 if ttl<30{return Err("Expired session".into());}
 *state.0.lock().map_err(|_|"Google session unavailable")?=Some(Session{token,expires:Instant::now()+Duration::from_secs(ttl-15)});Ok(())
}
async fn get(req:reqwest::RequestBuilder)->Result<Value,String>{
 let r=req.send().await.map_err(|_|"Google request failed")?;
 if !r.status().is_success(){return Err(format!("Google HTTP {}. Check API enablement, permissions and session.",r.status().as_u16()));}
 r.json().await.map_err(|_|"Cannot decode Google response".into())
}
#[derive(Serialize)]
pub struct Mail {subject:String,sender:String,date:String,unread:bool}
fn header(v:&Value,name:&str)->String{v.pointer("/payload/headers").and_then(Value::as_array).and_then(|a|a.iter().find(|h|h.get("name").and_then(Value::as_str).is_some_and(|s|s.eq_ignore_ascii_case(name)))).and_then(|h|h.get("value")).and_then(Value::as_str).unwrap_or("").chars().take(500).collect()}
#[tauri::command]
pub async fn google_mail(state:State<'_,GoogleState>)->Result<Vec<Mail>,String>{
 let token=token(&state)?;let c=client()?;
 let list=get(c.get("https://gmail.googleapis.com/gmail/v1/users/me/messages").query(&[("labelIds","INBOX"),("maxResults","20")]).bearer_auth(&token)).await?;
 let mut output=Vec::new();
 if let Some(rows)=list.get("messages").and_then(Value::as_array){for row in rows.iter().take(20){
  let Some(id)=row.get("id").and_then(Value::as_str) else{continue};
  if id.is_empty()||!id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){continue;}
  let v=get(c.get(format!("https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}")).query(&[("format","metadata"),("metadataHeaders","From"),("metadataHeaders","Subject"),("metadataHeaders","Date")]).bearer_auth(&token)).await?;
  output.push(Mail{subject:header(&v,"Subject"),sender:header(&v,"From"),date:header(&v,"Date"),unread:v.get("labelIds").and_then(Value::as_array).is_some_and(|a|a.iter().any(|x|x.as_str()==Some("UNREAD")))});
 }}
 Ok(output)
}
#[derive(Serialize)]
pub struct Event {title:String,start:String}
#[tauri::command]
pub async fn google_calendar(state:State<'_,GoogleState>)->Result<Vec<Event>,String>{
 let token=token(&state)?;let now=chrono::Utc::now().to_rfc3339();
 let v=get(client()?.get("https://www.googleapis.com/calendar/v3/calendars/primary/events").query(&[("timeMin",now.as_str()),("singleEvents","true"),("orderBy","startTime"),("maxResults","20")]).bearer_auth(&token)).await?;
 Ok(v.get("items").and_then(Value::as_array).into_iter().flatten().take(20).map(|e|Event{title:e.get("summary").and_then(Value::as_str).unwrap_or("Untitled event").chars().take(500).collect(),start:e.pointer("/start/dateTime").or_else(||e.pointer("/start/date")).and_then(Value::as_str).unwrap_or("").to_owned()}).collect())
}
#[cfg(test)]mod tests{use super::*;#[test]fn pkce(){let a=random();assert_eq!(a.len(),43);assert_ne!(a,random());}#[test]fn headers(){let v=serde_json::json!({"payload":{"headers":[{"name":"subject","value":"Sample"}]}});assert_eq!(header(&v,"Subject"),"Sample");assert_eq!(header(&v,"From"),"");}}
