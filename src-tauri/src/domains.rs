use super::db;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{net::{IpAddr, SocketAddr}, time::{Duration, Instant}};
use tauri::AppHandle;

pub fn init(conn: &Connection) -> Result<(), String> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS domain_checks (
        domain TEXT PRIMARY KEY, renewal_date TEXT NOT NULL DEFAULT '',
        checked_at INTEGER, http_status INTEGER, latency_ms INTEGER,
        cert_expiry INTEGER, error TEXT
    );").map_err(|_| "Cannot initialize domain checks".into())
}
#[derive(Serialize)]
pub struct DomainRow {
    domain: String, projects: String, renewal_date: String, checked_at: Option<i64>,
    http_status: Option<i64>, latency_ms: Option<i64>, cert_expiry: Option<i64>, error: Option<String>
}
#[tauri::command]
pub fn list_domains(app: AppHandle) -> Result<Vec<DomainRow>, String> {
    let conn=db(&app)?;
    let mut stmt=conn.prepare("SELECT m.domain,group_concat(p.name, ', '),coalesce(d.renewal_date,''),d.checked_at,d.http_status,d.latency_ms,d.cert_expiry,d.error FROM project_metadata m JOIN projects p ON p.id=m.project_id LEFT JOIN domain_checks d ON d.domain=m.domain WHERE m.domain<>'' GROUP BY m.domain ORDER BY m.domain").map_err(|_| "Cannot list domains".to_string())?;
    let rows=stmt.query_map([], |r| Ok(DomainRow{domain:r.get(0)?,projects:r.get(1)?,renewal_date:r.get(2)?,checked_at:r.get(3)?,http_status:r.get(4)?,latency_ms:r.get(5)?,cert_expiry:r.get(6)?,error:r.get(7)?})).map_err(|_| "Cannot read domains".to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|_| "Cannot decode domains".into())
}
fn mapped(conn: &Connection, domain: &str) -> Result<(),String> {
    let present:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM project_metadata WHERE domain=?1)",[domain],|r|r.get(0)).map_err(|_|"Cannot find domain".to_string())?;
    if !present || !valid_domain(domain) {return Err("Select a mapped public domain".into());}
    Ok(())
}
fn valid_domain(s:&str)->bool {
    s.len()<=253 && s.contains('.') && s.parse::<IpAddr>().is_err() && s.split('.').all(|p| !p.is_empty() && p.len()<=63 && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|c| c.is_ascii_alphanumeric()||c==b'-')) && s.rsplit('.').next().map(|x|x.bytes().any(|c|c.is_ascii_alphabetic())).unwrap_or(false)
}
fn valid_date(s:&str)->bool {
    if s.is_empty(){return true;}
    let v=s.as_bytes();
    if v.len()!=10 || v[4]!=b'-' || v[7]!=b'-' || !v.iter().enumerate().all(|(i,c)|i==4||i==7||c.is_ascii_digit()){return false;}
    let y=s[0..4].parse::<u32>().unwrap_or(0);let m=s[5..7].parse::<u32>().unwrap_or(0);let d=s[8..10].parse::<u32>().unwrap_or(0);
    let max=match m {1|3|5|7|8|10|12=>31,4|6|9|11=>30,2 if y%4==0&&(y%100!=0||y%400==0)=>29,2=>28,_=>0};
    y>=1900&&d>=1&&d<=max
}
#[tauri::command]
pub fn save_renewal(app:AppHandle, domain:String, date:String)->Result<(),String>{
    let conn=db(&app)?;mapped(&conn,&domain)?;
    if !valid_date(&date){return Err("Enter a valid renewal date".into());}
    conn.execute("INSERT INTO domain_checks(domain,renewal_date) VALUES(?1,?2) ON CONFLICT(domain) DO UPDATE SET renewal_date=excluded.renewal_date",params![domain,date]).map_err(|_|"Cannot save renewal date".to_string())?;
    Ok(())
}
fn public_ip(ip:IpAddr)->bool {
    match ip {
        IpAddr::V4(v)=>{let [a,b,c,_]=v.octets(); !(a==0||a==10||a==127||a>=224||(a==100&&(64..=127).contains(&b))||(a==169&&b==254)||(a==172&&(16..=31).contains(&b))||(a==192&&(b==168||b==0||(b==88&&c==99)))||(a==198&&(b==18||b==19||(b==51&&c==100)))||(a==203&&b==0&&c==113))},
        IpAddr::V6(v)=>{let s=v.segments();(s[0]&0xe000)==0x2000 && s[0]!=0x2002 && !(s[0]==0x2001 && (s[1]<0x0200||s[1]==0x0db8)) && !(s[0]==0x3fff && s[1]<0x1000)}
    }
}
struct Check {status:Option<i64>,latency:Option<i64>,expiry:Option<i64>,error:Option<String>}
impl Check { fn failed(s:&str)->Self {Self{status:None,latency:None,expiry:None,error:Some(s.into())}} }
async fn probe(domain:&str)->Check{
    let start=Instant::now();
    let addrs:Vec<SocketAddr>=match tokio::time::timeout(Duration::from_secs(8),tokio::net::lookup_host((domain,443))).await {
        Ok(Ok(a))=>a.collect(), _=>return Check::failed("DNS lookup failed or timed out")
    };
    if addrs.is_empty()||addrs.iter().any(|a|!public_ip(a.ip())){return Check::failed("Domain did not resolve exclusively to public addresses");}
    let client=match reqwest::Client::builder().timeout(Duration::from_secs(12)).no_proxy().redirect(reqwest::redirect::Policy::none()).resolve_to_addrs(domain,&addrs).tls_info(true).user_agent("SegevOps/0.1").build(){Ok(c)=>c,Err(_)=>return Check::failed("Cannot initialize HTTPS check")};
    let response=match client.head(format!("https://{domain}/")).send().await {Ok(r)=>r,Err(_)=>return Check::failed("HTTPS request failed: network, TLS or timeout")};
    let expiry=response.extensions().get::<reqwest::tls::TlsInfo>().and_then(|i|i.peer_certificate()).and_then(|der|x509_parser::parse_x509_certificate(der).ok().map(|(_,c)|c.validity().not_after.timestamp()));
    Check{status:Some(response.status().as_u16() as i64),latency:Some(start.elapsed().as_millis().min(i64::MAX as u128) as i64),expiry,error:None}
}
#[tauri::command]
pub async fn check_domain(app:AppHandle,domain:String)->Result<(),String>{
    {let conn=db(&app)?;mapped(&conn,&domain)?;}
    let result=probe(&domain).await;
    let conn=db(&app)?;mapped(&conn,&domain)?;
    conn.execute("INSERT INTO domain_checks(domain,checked_at,http_status,latency_ms,cert_expiry,error) VALUES(?1,unixepoch(),?2,?3,?4,?5) ON CONFLICT(domain) DO UPDATE SET checked_at=excluded.checked_at,http_status=excluded.http_status,latency_ms=excluded.latency_ms,cert_expiry=excluded.cert_expiry,error=excluded.error",params![domain,result.status,result.latency,result.expiry,result.error]).map_err(|_|"Cannot save domain check".to_string())?;
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn dates(){assert!(valid_date("2028-02-29"));assert!(!valid_date("2027-02-29"));assert!(!valid_date("2026-13-01"));}
    #[test]fn domains(){assert!(valid_domain("example.com.au"));assert!(!valid_domain("127.0.0.1"));assert!(!valid_domain("example.com/path"));}
    #[test]fn addresses(){for s in ["127.0.0.1","10.0.0.1","169.254.169.254","192.168.1.1","::1","::ffff:127.0.0.1","fc00::1"]{assert!(!public_ip(s.parse().unwrap()));}assert!(public_ip("8.8.8.8".parse().unwrap()));}
}
