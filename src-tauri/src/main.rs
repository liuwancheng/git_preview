#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod recent;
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
#[derive(serde::Serialize)]
struct Opened {
    #[serde(flatten)]
    snapshot: repo::Snapshot,
    view: Option<recent::View>,
    cache_warning: Option<String>,
}
#[tauri::command]
async fn open_repo(
    app: tauri::AppHandle,
    pick: bool,
    recent_root: Option<String>,
) -> Result<Option<Opened>, String> {
    task(move || {
        let dir = if pick {
            rfd::FileDialog::new()
                .set_title("打开 Git 仓库")
                .pick_folder()
        } else if let Some(name) = recent_root {
            recent::restore(&recent::location(&app)?, Some(&name))?
        } else {
            // Finder may supply process arguments that are not a repository path.
            let arg = std::env::args_os()
                .skip(1)
                .find(|arg| !arg.to_string_lossy().starts_with('-'))
                .map(PathBuf::from);
            match arg {
                Some(dir) => Some(dir),
                None => recent::restore(&recent::location(&app)?, None)?,
            }
        };
        let Some(dir) = dir else { return Ok(None) };
        let path = repo::root(&dir)?;
        let snapshot = repo::status(&path)?;
        let saved = recent::location(&app).and_then(|dir| recent::record(&dir, &path));
        let (view, cache_warning) = match saved {
            Ok(view) => (view, None),
            Err(e) => (None, Some(e)),
        };
        *REPO.write().map_err(|e| e.to_string())? = Some(path);
        Ok(Some(Opened {
            snapshot,
            view,
            cache_warning,
        }))
    })
    .await
}
#[tauri::command]
async fn snapshot() -> Result<repo::Snapshot, String> {
    task(|| repo::status(&current()?)).await
}
#[tauri::command]
async fn fetch_remotes() -> Result<Option<std::collections::HashMap<String, String>>, String> {
    let path = current()?;
    task(move || repo::fetch_remotes(&path)).await
}
#[tauri::command]
async fn branches() -> Result<Vec<repo::Branch>, String> {
    task(|| repo::branches(&current()?)).await
}
#[tauri::command]
async fn history(id: String, upstream: String, offset: u32) -> Result<Vec<repo::Commit>, String> {
    task(move || repo::history(&current()?, &id, &upstream, offset)).await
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
fn portable_data() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let parent = exe.parent().unwrap();
    let root = parent
        .ancestors()
        .find(|p| p.join("project-env.ps1").is_file())
        .unwrap_or(parent);
    root.join(".local")
}
#[cfg(windows)]
fn configure_portable_data() {
    let local = portable_data();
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
            open_repo,
            recent::repositories,
            snapshot,
            fetch_remotes,
            branches,
            history,
            revision,
            contents
        ])
        .run(tauri::generate_context!())
        .expect("Git Preview 启动失败");
}
