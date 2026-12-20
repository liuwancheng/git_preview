use super::*;

#[test]
fn encodings_and_boundaries() {
    assert_eq!(decode(&[0xef, 0xbb, 0xbf, 65]).unwrap().content, "A");
    assert_eq!(decode(&[0xd6, 0xd0, 0xce, 0xc4]).unwrap().content, "中文");
    assert!(decode(&[0, 1]).is_err());
    for path in ["../outside", ".git/config", "/absolute", "test/./bad"] {
        assert!(check_path(path).is_err())
    }
    assert_eq!(check_path("X:/bad").is_err(), cfg!(windows));
    assert_eq!(check_path(r"dir\file").is_err(), cfg!(windows));
    assert!(check_path("路径 with spaces/代码.cpp").is_ok());
}

#[cfg(unix)]
#[test]
fn unix_paths_and_links() {
    use std::os::unix::fs::symlink;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../.local/tests")
        .join(format!(
            "unix-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let repo = dir.join("测试 repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-b", "main"]).unwrap();
    let file = r"label:one\two.cpp";
    fs::write(repo.join(file), "Hello").unwrap();
    symlink("..", repo.join("outside")).unwrap();
    fs::write(dir.join("private.txt"), "outside").unwrap();
    assert!(working(&repo, "outside/private.txt").is_err());
    assert_eq!(working(&repo, "outside").unwrap(), b"..");
    let f = status(&repo)
        .unwrap()
        .files
        .into_iter()
        .find(|f| f.path == file)
        .unwrap();
    assert_eq!(contents(&repo, f, "").unwrap().after.content, "Hello");
}

#[test]
fn staged_worktree_and_history() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../.local/tests")
        .join(format!(
            "repo-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    let g = |a: &[&str]| git(&dir, a).unwrap();
    g(&["init", "-b", "main"]);
    g(&["config", "core.autocrlf", "false"]);
    let file = dir.join("文件 A.cpp");
    fs::write(&file, "int a = 1;\n").unwrap();
    g(&["add", "."]);
    g(&[
        "-c",
        "user.name=Tester",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-m",
        "root",
    ]);
    fs::write(&file, "int a = 2;\n").unwrap();
    g(&["add", "."]);
    fs::write(&file, "int a = 3;\n").unwrap();
    fs::write(dir.join("new.cpp"), "// new").unwrap();
    let snap = status(&dir).unwrap();
    assert_eq!(snap.files.len(), 3);
    assert_eq!(branches(&dir).unwrap().len(), 1);
    let area = |kind: &str| {
        contents(
            &dir,
            snap.files.iter().find(|f| f.area == kind).unwrap().clone(),
            "",
        )
        .unwrap()
    };
    let work = area("work");
    let staged = area("index");
    assert_eq!(work.before.content, "int a = 2;\n");
    assert_eq!(work.after.content, "int a = 3;\n");
    assert_eq!(work.counts, Some((1, 1)));
    assert_eq!(staged.counts, Some((1, 1)));
    assert_eq!(work.before.content, staged.after.content);
    assert_eq!(staged.before.content, "int a = 1;\n");
    assert_eq!(area("new").after.content, "// new");
    let id = &history(&dir, &snap.head, 0).unwrap()[0].id;
    let root = revision(&dir, id).unwrap();
    assert_eq!(
        contents(&dir, root[0].clone(), id).unwrap().counts,
        Some((1, 0))
    );
    assert_eq!(
        contents(&dir, root[0].clone(), id).unwrap().after.content,
        staged.before.content
    );
    fs::write(&file, "int a = 1;\n").unwrap();
    g(&["add", "文件 A.cpp"]);
    g(&["mv", "文件 A.cpp", "new name.cpp"]);
    let rename = status(&dir)
        .unwrap()
        .files
        .into_iter()
        .find(|f| f.status == "R")
        .unwrap();
    assert_eq!(rename.old, "文件 A.cpp");
    assert_eq!(
        contents(&dir, rename, "").unwrap().before.content,
        "int a = 1;\n"
    );
}
