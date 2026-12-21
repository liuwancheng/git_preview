use encoding_rs::{GBK, UTF_16BE, UTF_16LE};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

type Res<T> = Result<T, String>;
const LIMIT: usize = 8 * 1024 * 1024;

fn git_binary() -> &'static str {
    // Finder-launched applications don't inherit shell configuration.
    #[cfg(target_os = "macos")]
    for path in ["/opt/homebrew/bin/git", "/usr/local/bin/git"] {
        if Path::new(path).is_file() {
            return path;
        }
    }
    "git"
}
fn git(dir: &Path, args: &[&str]) -> Res<Vec<u8>> {
    let mut cmd = Command::new(git_binary());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let out = cmd
        .current_dir(dir)
        .args([
            "--no-optional-locks",
            "--literal-pathspecs",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
        ])
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_PAGER", "cat")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("无法运行 Git，请检查 Git 安装和目录。{e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}
fn text(dir: &Path, args: &[&str]) -> Res<String> {
    Ok(String::from_utf8_lossy(&git(dir, args)?)
        .trim_end_matches(['\r', '\n'])
        .to_string())
}
pub fn root(dir: &Path) -> Res<PathBuf> {
    Ok(text(dir, &["rev-parse", "--show-toplevel"])?.into())
}
// Only explicit refresh may access the network. Keep the user's FETCH_HEAD,
// local branches, tags, working tree and index intact.
pub fn fetch_remotes(dir: &Path) -> Res<Option<HashMap<String, String>>> {
    let remotes = text(dir, &["remote"])?;
    if remotes.is_empty() {
        return Ok(None);
    }
    let mut failed = Vec::new();
    let mut confirmed = HashMap::new();
    for remote in remotes.lines() {
        let mapping = text(
            dir,
            &["config", "--get-all", &format!("remote.{remote}.fetch")],
        )
        .unwrap_or_default();
        let specs: Vec<_> = mapping.lines().collect();
        if specs.is_empty()
            || specs.iter().any(|s| {
                !s.starts_with('^')
                    && !s
                        .split_once(':')
                        .is_some_and(|(_, dest)| dest.starts_with("refs/remotes/"))
            })
        {
            failed.push(format!("{remote} 的抓取配置不只写入远程跟踪分支，已跳过"));
            continue;
        }
        let mut args = vec![
            "fetch",
            "--no-write-fetch-head",
            "--no-prune",
            "--no-tags",
            "--no-recurse-submodules",
            "--no-auto-maintenance",
            "--refmap=",
            "--",
            remote,
        ];
        args.extend(specs);
        // --verbose includes unchanged tips. A cached branch missing from the
        // fetch result (e.g. deleted on the server) is never marked current.
        let mut report = args.clone();
        report.splice(1..1, ["--porcelain", "--verbose"]);
        let result = text(dir, &report).or_else(|err| {
            if err.contains("unknown option") && err.contains("porcelain") {
                git(dir, &args).map(|_| String::new())
            } else {
                Err(err)
            }
        });
        match result {
            Ok(output) => {
                for row in output.lines() {
                    // Fast-forward updates have a space as their status flag.
                    let mut fields = row.split_whitespace().rev();
                    if let (Some(name), Some(hash)) = (fields.next(), fields.next()) {
                        if name.starts_with("refs/remotes/") && valid(hash).is_ok() {
                            confirmed.insert(name.to_string(), hash.to_string());
                        }
                    }
                }
            }
            Err(err) => {
                // Remote URLs in raw Git errors can contain credentials.
                let reason = if err.contains("denied")
                    || err.contains("Authentication")
                    || err.contains("credentials")
                {
                    "请检查 Git 登录或 SSH 权限"
                } else {
                    "请检查网络和远端配置"
                };
                failed.push(format!("{remote} 获取失败，{reason}"));
            }
        }
    }
    if failed.is_empty() {
        Ok(Some(confirmed))
    } else {
        Err(failed.join("；"))
    }
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Change {
    path: String,
    old: String,
    status: String,
    area: String,
    stamp: String,
}
fn change(path: &str, old: &str, status: &str, area: &str) -> Change {
    Change {
        path: path.into(),
        old: old.into(),
        status: status.into(),
        area: area.into(),
        stamp: String::new(),
    }
}
#[derive(Serialize)]
pub struct Snapshot {
    root: String,
    branch: String,
    upstream: String,
    upstream_ref: String,
    upstream_id: String,
    ahead: u32,
    behind: u32,
    head: String,
    files: Vec<Change>,
}
pub fn status(dir: &Path) -> Res<Snapshot> {
    let output = text(
        dir,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--ahead-behind",
            "--untracked-files=all",
            "--ignore-submodules=dirty",
        ],
    )?;
    let mut parts = output.split_terminator('\0');
    let header = parts.next().unwrap_or("").trim_start_matches("## ");
    let (pair, counts) = header.split_once(" [").unwrap_or((header, ""));
    let (branch, upstream) = pair.split_once("...").unwrap_or((pair, ""));
    let count = |name: &str| {
        counts
            .split_once(name)
            .and_then(|(_, n)| n.split([',', ']']).next()?.parse().ok())
            .unwrap_or(0)
    };
    let mut files = vec![];
    while let Some(entry) = parts.next() {
        let Some(path) = entry.get(3..) else { continue };
        let xy = &entry[..2];
        let old = if xy.contains(['R', 'C']) {
            parts.next().unwrap_or(path)
        } else {
            path
        };
        let mut work = |code: &str, area: &str| {
            let mut item = change(path, path, code, area);
            if let Ok(m) = dir.join(path).symlink_metadata() {
                item.stamp = format!("{:?}/{}", m.modified().ok(), m.len());
            }
            files.push(item)
        };
        if xy == "??" {
            work("?", "new")
        } else if xy.contains('U') || matches!(xy, "DD" | "AA") {
            work("U", "conflict")
        } else {
            if &xy[1..] != " " {
                work(&xy[1..], "work")
            }
            if &xy[..1] != " " {
                files.push(change(path, old, &xy[..1], "index"))
            }
        }
    }
    let index_path = if dir.join(".git").is_file() {
        dir.join(text(dir, &["rev-parse", "--git-path", "index"])?)
    } else {
        dir.join(".git/index")
    };
    let index = index_path.metadata().and_then(|m| m.modified()).ok();
    for item in &mut files {
        if item.area == "index" || item.area == "work" {
            item.stamp.push_str(&format!("{index:?}"));
        }
    }
    let mut revisions = vec!["rev-parse", "--revs-only", "HEAD"];
    if !upstream.is_empty() && !counts.starts_with("gone") {
        revisions.extend(["@{upstream}", "--symbolic-full-name", "@{upstream}"]);
    }
    let ids = text(dir, &revisions)
        .or_else(|_| text(dir, &["rev-parse", "--verify", "HEAD"]))
        .unwrap_or_default();
    let mut lines = ids.lines();
    let head = lines.next().unwrap_or_default().to_string();
    Ok(Snapshot {
        root: dir.to_string_lossy().into(),
        branch: branch
            .trim_start_matches("No commits yet on ")
            .trim_start_matches("Initial commit on ")
            .into(),
        upstream: upstream.into(),
        upstream_id: lines.next().unwrap_or_default().into(),
        upstream_ref: lines.next().unwrap_or_default().into(),
        ahead: count("ahead "),
        behind: count("behind "),
        head,
        files,
    })
}

#[derive(Serialize)]
pub struct Branch {
    name: String,
    id: String,
    remote: bool,
    current: bool,
    subject: String,
    date: String,
    upstream: String,
}
pub fn branches(dir: &Path) -> Res<Vec<Branch>> {
    let out=text(dir,&["for-each-ref","--sort=-committerdate","--format=%(refname)%00%(refname:short)%00%(objectname)%00%(HEAD)%00%(subject)%00%(committerdate:short)%00%(symref)%00%(upstream:short)","refs/heads","refs/remotes"])?;
    Ok(out
        .lines()
        .filter_map(|s| {
            let v: Vec<_> = s.split('\0').collect();
            if v.len() != 8 || !v[6].is_empty() {
                return None;
            }
            Some(Branch {
                name: v[1].into(),
                id: v[2].into(),
                remote: v[0].starts_with("refs/remotes/"),
                current: v[3] == "*",
                subject: v[4].into(),
                date: v[5].into(),
                upstream: v[7].into(),
            })
        })
        .collect())
}
fn valid(id: &str) -> Res<()> {
    if matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err("无效的提交标识".into())
    }
}
#[derive(Serialize)]
pub struct Commit {
    id: String,
    author: String,
    date: String,
    subject: String,
    side: &'static str,
}
pub fn history(dir: &Path, id: &str, upstream: &str, offset: u32) -> Res<Vec<Commit>> {
    if id.is_empty() {
        return Ok(vec![]);
    }
    valid(id)?;
    let skip = format!("--skip={offset}");
    let mut args = vec![
        "log",
        "--date-order",
        "-n",
        "80",
        &skip,
        "--format=%H%x00%an%x00%ad%x00%s",
        "--date=format-local:%Y-%m-%d %H:%M",
        id,
    ];
    let mut sides = HashMap::new();
    if !upstream.is_empty() && upstream != id {
        valid(upstream)?;
        args.push(upstream);
        let delta = text(
            dir,
            &["rev-list", "--left-right", &format!("{id}...{upstream}")],
        )?;
        for row in delta.lines() {
            if let Some(hash) = row.strip_prefix('<') {
                sides.insert(hash.to_owned(), "local");
            }
            if let Some(hash) = row.strip_prefix('>') {
                sides.insert(hash.to_owned(), "remote");
            }
        }
    }
    args.push("--");
    let out = text(dir, &args)?;
    Ok(out
        .lines()
        .filter_map(|s| {
            let v: Vec<_> = s.splitn(4, '\0').collect();
            if v.len() != 4 {
                return None;
            }
            Some(Commit {
                id: v[0].into(),
                author: v[1].into(),
                date: v[2].into(),
                subject: v[3].into(),
                side: sides.get(v[0]).copied().unwrap_or(""),
            })
        })
        .collect())
}
pub fn revision(dir: &Path, id: &str) -> Res<Vec<Change>> {
    valid(id)?;
    let out = text(
        dir,
        &[
            "diff-tree",
            "--no-commit-id",
            "--root",
            "-r",
            "-M",
            "--first-parent",
            "--diff-merges=first-parent",
            "--name-status",
            "-z",
            id,
            "--",
        ],
    )?;
    let mut parts = out.split_terminator('\0');
    let mut files = vec![];
    while let Some(status) = parts.next() {
        let Some(old) = parts.next() else { break };
        let path = if status.starts_with(['R', 'C']) {
            parts.next().ok_or("无法解析重命名")?
        } else {
            old
        };
        files.push(change(path, old, &status[..1], "commit"))
    }
    Ok(files)
}
fn check_path(path: &str) -> Res<()> {
    if path.is_empty()
        || path.contains('\0')
        || (cfg!(windows) && path.contains([':', '\\']))
        || path
            .split('/')
            .any(|p| matches!(p, "" | "." | "..") || p.eq_ignore_ascii_case(".git"))
    {
        return Err("无法预览此路径".into());
    }
    Ok(())
}
fn blob(dir: &Path, spec: &str) -> Res<Vec<u8>> {
    let size = text(dir, &["cat-file", "-s", spec])?
        .parse::<usize>()
        .map_err(|e| e.to_string())?;
    if size > LIMIT {
        return Err("单侧文件超过 8 MiB，已暂停全文加载".into());
    }
    git(dir, &["cat-file", "blob", spec])
}
fn working(dir: &Path, path: &str) -> Res<Vec<u8>> {
    let file = dir.join(path);
    let m = file.symlink_metadata().map_err(|e| e.to_string())?;
    if m.is_symlink() {
        return Ok(fs::read_link(&file)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .as_bytes()
            .to_vec());
    }
    if !m.is_file() {
        return Err("目录或子模块暂不支持文本预览".into());
    }
    let canonical = fs::canonicalize(&file).map_err(|e| e.to_string())?;
    if !canonical.starts_with(fs::canonicalize(dir).map_err(|e| e.to_string())?) {
        return Err("文件位于仓库外".into());
    }
    let mut bytes = vec![];
    fs::File::open(canonical)
        .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("单侧文件超过 8 MiB，已暂停全文加载".into());
    }
    Ok(bytes)
}
#[derive(Serialize)]
pub struct Source {
    content: String,
    encoding: String,
    eol: String,
}
fn decode(bytes: &[u8]) -> Res<Source> {
    let (content, encoding) = if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        let enc = if bytes[0] == 255 { UTF_16LE } else { UTF_16BE };
        (enc.decode(&bytes[2..]).0.into_owned(), enc.name())
    } else if bytes.contains(&0) {
        return Err("二进制文件，不显示文本差异".into());
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        if let Some(v) = s.strip_prefix('\u{feff}') {
            (v.into(), "UTF-8 BOM")
        } else {
            (s.into(), "UTF-8")
        }
    } else {
        let (s, _, err) = GBK.decode(bytes);
        if err {
            return Err("二进制文件或无法识别的文本编码".into());
        }
        (s.into_owned(), "GBK")
    };
    let eol = if content.contains("\r\n") {
        "CRLF"
    } else {
        "LF"
    };
    Ok(Source {
        content,
        encoding: encoding.into(),
        eol: eol.into(),
    })
}
#[derive(Serialize)]
pub struct Diff {
    before: Source,
    after: Source,
    counts: Option<(u32, u32)>,
}
fn numstat(dir: &Path, area: &str, path: &str, old: &str, id: &str) -> Option<(u32, u32)> {
    let mut args = match area {
        "index" => vec!["diff", "--cached"],
        "work" => vec!["diff"],
        "commit" => vec![
            "diff-tree",
            "--no-commit-id",
            "--diff-merges=first-parent",
            "--root",
            "-r",
            id,
        ],
        _ => return None,
    };
    args.extend([
        "--no-ext-diff",
        "--no-textconv",
        "-M",
        "--numstat",
        "-z",
        "--",
        path,
    ]);
    if old != path {
        args.push(old)
    }
    let out = text(dir, &args).ok()?;
    let mut columns = out.split('\t');
    Some((columns.next()?.parse().ok()?, columns.next()?.parse().ok()?))
}
pub fn contents(dir: &Path, f: Change, id: &str) -> Res<Diff> {
    check_path(&f.path)?;
    check_path(&f.old)?;
    let Change {
        path,
        old,
        status,
        area,
        ..
    } = f;
    if area == "commit" {
        valid(id)?
    }
    let before = if matches!(status.as_str(), "A" | "?") {
        vec![]
    } else {
        match area.as_str() {
            "index" | "conflict" => blob(dir, &format!("HEAD:{old}"))?,
            "work" => blob(dir, &format!(":{old}"))?,
            "commit" => blob(dir, &format!("{id}^1:{old}"))?,
            _ => return Err("未知的对比方式".into()),
        }
    };
    let after = if status == "D" {
        vec![]
    } else {
        match area.as_str() {
            "index" => blob(dir, &format!(":{path}"))?,
            "work" | "new" | "conflict" => working(dir, &path)?,
            "commit" => blob(dir, &format!("{id}:{path}"))?,
            _ => return Err("未知的对比方式".into()),
        }
    };
    let counts = if area == "new" {
        Some((after.split_inclusive(|b| *b == b'\n').count() as u32, 0))
    } else {
        numstat(dir, &area, &path, &old, id)
    };
    Ok(Diff {
        before: decode(&before)?,
        after: decode(&after)?,
        counts,
    })
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
