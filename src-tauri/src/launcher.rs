use super::db;
use tauri::AppHandle;

#[tauri::command]
pub fn launch_project(app:AppHandle,id:i64,tool:String)->Result<(),String>{
    let folder:String=db(&app)?.query_row("SELECT local_folder FROM project_metadata WHERE project_id=?1",[id],|r|r.get(0)).map_err(|_|"Save a local project folder first".to_string())?;
    launch(&folder,&tool)
}
#[cfg(windows)]
fn launch(folder:&str,tool:&str)->Result<(),String>{
    use std::{path::{Path,PathBuf,Component,Prefix},process::Command,os::windows::process::CommandExt};
    let path=Path::new(folder);
    if !path.is_absolute() || !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_))) {return Err("Use an absolute local Windows drive path".into());}
    let folder=path.canonicalize().map_err(|_|"Saved project folder does not exist".to_string())?;
    if !folder.is_dir() || !matches!(folder.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_))) {return Err("Select an existing local directory".into());}
    let candidates:Vec<PathBuf>=match tool{
        "folder"=>std::env::var_os("WINDIR").map(|v|vec![PathBuf::from(v).join("explorer.exe")]).unwrap_or_default(),
        "vscode"=>[("LOCALAPPDATA","Programs/Microsoft VS Code/Code.exe"),("ProgramFiles","Microsoft VS Code/Code.exe")].iter().filter_map(|(env,rel)|std::env::var_os(env).map(|p|PathBuf::from(p).join(rel))).collect(),
        "claude"=>[("USERPROFILE",".local/bin/claude.exe"),("LOCALAPPDATA","Programs/claude-code/claude.exe")].iter().filter_map(|(env,rel)|std::env::var_os(env).map(|p|PathBuf::from(p).join(rel))).collect(),
        _=>return Err("Unsupported launcher".into())
    };
    let exe=candidates.into_iter().find(|p|p.is_absolute()&&p.is_file()).ok_or("Application not found in supported installation locations")?;
    let mut command=Command::new(exe);
    if tool=="claude"{command.current_dir(&folder).creation_flags(0x00000010);}else{command.arg(&folder);}
    command.spawn().map_err(|_|"Unable to launch application".to_string())?;
    Ok(())
}
#[cfg(not(windows))]
fn launch(_folder:&str,_tool:&str)->Result<(),String>{Err("Project launchers are Windows-only".into())}

#[tauri::command]
pub fn open_project_link(app:AppHandle,id:i64,kind:String)->Result<(),String>{
    let conn=db(&app)?;
    let (repo,domain,lovable):(Option<String>,Option<String>,Option<String>)=conn.query_row("SELECT p.repository_url,m.domain,m.lovable_url FROM projects p LEFT JOIN project_metadata m ON p.id=m.project_id WHERE p.id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"Project not found".to_string())?;
    let raw=match kind.as_str(){"github"=>repo.unwrap_or_default(),"lovable"=>lovable.unwrap_or_default(),"website"=>format!("https://{}/",domain.unwrap_or_default()),_=>return Err("Unsupported link type".into())};
    let url=validated_link(&kind,&raw)?;
    open::that(url.as_str()).map_err(|_|"Cannot open system browser".to_string())
}
fn validated_link(kind:&str,raw:&str)->Result<reqwest::Url,String>{
    let url=reqwest::Url::parse(raw).map_err(|_|"Save a valid project link first".to_string())?;
    let host=url.host_str().ok_or("Missing link host")?;
    if url.scheme()!="https"||!url.username().is_empty()||url.password().is_some()||url.port().is_some(){return Err("Only ordinary HTTPS links are allowed".into());}
    let permitted=match kind{
       "github"=>host=="github.com",
       "lovable"=>host=="lovable.dev"||host=="www.lovable.dev",
       "website"=>(host.contains('.')&&host.parse::<std::net::IpAddr>().is_err()&&!host.ends_with(".local")&&!host.ends_with(".localhost")&&!host.ends_with(".internal")),
       _=>false
    };
    if !permitted{return Err("Link host does not match the selected service".into());}
    Ok(url)
}
#[cfg(test)]
mod link_tests{
    use super::*;
    #[test]fn restrict_links(){
        assert!(validated_link("github","https://github.com/example/repo").is_ok());
        assert!(validated_link("lovable","https://lovable.dev/projects/example").is_ok());
        assert!(validated_link("website","https://example.com/").is_ok());
        assert!(validated_link("github","https://github.com.evil.example/").is_err());
        assert!(validated_link("lovable","file:///C:/test").is_err());
        assert!(validated_link("website","https://127.0.0.1/").is_err());
    }
}
