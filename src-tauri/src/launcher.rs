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
