#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod repo;
use std::{path::PathBuf, sync::RwLock};

static REPO: RwLock<Option<PathBuf>> = RwLock::new(None);
async fn task<T: Send + 'static>(
    op: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(op)
        .await
        .map_err(|e| e.to_string())?
}
fn current() -> Result<PathBuf, String> {
    REPO.read()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("请先打开仓库".into())
}
#[tauri::command]
async fn open_repo(pick: bool) -> Result<Option<repo::Snapshot>, String> {
    task(move || {
        let dir = if pick {
            rfd::FileDialog::new()
                .set_title("打开 Git 仓库")
                .pick_folder()
        } else {
            // Finder may supply process arguments that are not a repository path.
            std::env::args_os()
                .skip(1)
                .find(|arg| !arg.to_string_lossy().starts_with('-'))
                .map(PathBuf::from)
        };
        let Some(dir) = dir else { return Ok(None) };
        let path = repo::root(&dir)?;
        let data = repo::status(&path)?;
        *REPO.write().map_err(|e| e.to_string())? = Some(path);
        Ok(Some(data))
    })
    .await
}
#[tauri::command]
async fn snapshot() -> Result<repo::Snapshot, String> {
    task(|| repo::status(&current()?)).await
}
#[tauri::command]
async fn branches() -> Result<Vec<repo::Branch>, String> {
    task(|| repo::branches(&current()?)).await
}
#[tauri::command]
async fn history(id: String, offset: u32) -> Result<Vec<repo::Commit>, String> {
    task(move || repo::history(&current()?, &id, offset)).await
}
#[tauri::command]
async fn revision(id: String) -> Result<Vec<repo::Change>, String> {
    task(move || repo::revision(&current()?, &id)).await
}
#[tauri::command]
async fn contents(file: repo::Change, id: String) -> Result<repo::Diff, String> {
    task(move || repo::contents(&current()?, file, &id)).await
}

// Keep the Windows portable build's data in the project. Unix installs may
// live in a read-only app bundle or system directory.
#[cfg(windows)]
fn configure_portable_data() {
    let exe = std::env::current_exe().unwrap();
    let parent = exe.parent().unwrap();
    let root = parent
        .ancestors()
        .find(|p| p.join("project-env.ps1").is_file())
        .unwrap_or(parent);
    let local = root.join(".local");
    let temp = local.join("tmp");
    if std::fs::create_dir_all(&temp).is_err() {
        return;
    }
    std::env::set_var("TEMP", &temp);
    std::env::set_var("TMP", &temp);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", local.join("webview"));
}

fn main() {
    #[cfg(windows)]
    configure_portable_data();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            open_repo, snapshot, branches, history, revision, contents
        ])
        .run(tauri::generate_context!())
        .expect("Git Preview 启动失败");
}
