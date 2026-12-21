use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    tab: String,
    branch: String,
    remote: bool,
    commit: String,
    offset: usize,
    file: String,
    filter: String,
    split: bool,
    partial: bool,
    ignore: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Entry {
    root: String,
    #[serde(default)]
    pinned: bool,
    view: Option<View>,
    #[serde(skip_deserializing, skip_serializing_if = "std::ops::Not::not")]
    missing: bool,
}

#[cfg(windows)]
pub fn location(_: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(super::portable_data())
}
#[cfg(not(windows))]
pub fn location(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    app.path().app_data_dir().map_err(|e| e.to_string())
}

// Serialize the full read-modify-write cycle across app windows. The order on
// disk is always most-recent first, independent of the menu's pin grouping.
fn access<T>(dir: &Path, op: impl FnOnce(&mut Vec<Entry>) -> (T, bool)) -> Result<T, String> {
    let run = || -> std::io::Result<T> {
        fs::create_dir_all(dir)?;
        let _lock = {
            let f = fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(dir.join("repositories.lock"))?;
            f.lock()?;
            f
        };
        let path = dir.join("repositories.json");
        let mut entries = match fs::read(&path) {
            Ok(data) => match serde_json::from_slice(&data) {
                Ok(entries) => entries,
                Err(_) => {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos();
                    fs::rename(&path, dir.join(format!("repositories-{stamp}.broken.json")))?;
                    vec![]
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        let (result, dirty) = op(&mut entries);
        if dirty {
            let tmp = dir.join("repositories.tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(&entries)?)?;
            fs::rename(tmp, path)?;
        }
        Ok(result)
    };
    run().map_err(|e| format!("无法读写最近仓库列表 · {e}"))
}

fn same(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.replace('\\', "/").to_lowercase() == b.replace('\\', "/").to_lowercase()
    } else {
        a == b
    }
}

pub fn record(dir: &Path, path: &Path) -> Result<Option<View>, String> {
    let root = path.to_string_lossy().into_owned();
    access(dir, |entries| {
        let mut entry = entries
            .iter()
            .position(|e| same(&e.root, &root))
            .map(|i| entries.remove(i))
            .unwrap_or_default();
        entry.root = root;
        let saved = entry.view.clone();
        entries.insert(0, entry);
        (saved, true)
    })
}

pub fn restore(dir: &Path, root: Option<&str>) -> Result<Option<PathBuf>, String> {
    let path = access(dir, |entries| {
        let found = entries
            .iter()
            .find(|e| root.is_none_or(|s| same(&e.root, s)));
        (found.map(|e| PathBuf::from(&e.root)), false)
    })?;
    if root.is_some() && path.is_none() {
        return Err("此仓库已从列表移除，请重新选择".into());
    }
    if let Some(p) = &path {
        if !p.join(".git").exists() {
            return Err(format!(
                "仓库路径不可用，请从左上角重新选择 · {}",
                p.display()
            ));
        }
    }
    Ok(path)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    List,
    Pin,
    Unpin,
    Remove,
    Save,
}

fn update(
    dir: &Path,
    action: Action,
    root: &str,
    view: Option<View>,
) -> Result<Vec<Entry>, String> {
    let mut rows = access(dir, |entries| {
        if matches!(action, Action::List) {
            return (std::mem::take(entries), false);
        }
        let Some(i) = entries.iter().position(|e| same(&e.root, root)) else {
            return (vec![], false);
        };
        match action {
            Action::Pin => entries[i].pinned = true,
            Action::Unpin => entries[i].pinned = false,
            Action::Remove => {
                entries.remove(i);
            }
            Action::Save => entries[i].view = view,
            Action::List => unreachable!(),
        }
        (vec![], true)
    })?;
    // Avoid holding the file lock while probing possibly disconnected drives.
    for row in &mut rows {
        row.missing = !Path::new(&row.root).join(".git").exists();
    }
    Ok(rows)
}

#[tauri::command]
pub async fn repositories(
    app: tauri::AppHandle,
    action: Action,
    root: Option<String>,
    view: Option<View>,
) -> Result<Vec<Entry>, String> {
    super::task(move || {
        update(
            &location(&app)?,
            action,
            root.as_deref().unwrap_or_default(),
            view,
        )
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_roundtrip() {
        let dir = std::env::temp_dir().join(format!("recent-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a");
        let b = dir.join("b");
        fs::create_dir_all(a.join(".git")).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(b.join(".git"), "gitdir: worktree").unwrap();
        let name = a.to_str().unwrap();
        assert!(restore(&dir, None).unwrap().is_none());
        record(&dir, &a).unwrap();
        update(
            &dir,
            Action::Save,
            name,
            Some(View {
                split: true,
                ..View::default()
            }),
        )
        .unwrap();
        update(&dir, Action::Pin, name, None).unwrap();
        record(&dir, &b).unwrap();
        assert_eq!(restore(&dir, None).unwrap(), Some(b.clone()));
        assert!(record(&dir, &a).unwrap().unwrap().split);
        let rows = update(&dir, Action::List, "", None).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].pinned && !rows[1].missing);
        update(&dir, Action::Remove, name, None).unwrap();
        update(&dir, Action::Save, name, Some(View::default())).unwrap();
        assert!(a.join(".git").is_dir());
        assert!(restore(&dir, Some(name)).is_err());
        fs::remove_file(b.join(".git")).unwrap();
        assert!(restore(&dir, None).is_err());
        assert!(update(&dir, Action::List, "", None).unwrap()[0].missing);
        fs::remove_dir_all(dir).unwrap();
    }
}
