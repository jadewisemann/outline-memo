//! Vault를 `.md` 파일로 내보내고 다시 가져온다. Page마다 파일 하나이고, 맨 위 front matter에
//! 이름과 소속 Folder의 경로를 적는다. 본문은 편집기에 보이는 텍스트 그대로다.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use crate::{
    outline::{Outline, Removed},
    tree::{self, Place},
    vault::{Error, Outcome, Vault, name_key},
};

struct File {
    name: String,
    folders: Vec<Vec<String>>,
    body: String,
}

fn failed(path: &Path) -> impl FnOnce(io::Error) -> Error {
    move |e| Error::Refused(format!("{}: {e}", path.display()))
}

/// 사용자가 적은 폴더 경로. `~`는 홈 폴더다.
fn folder(path: &str) -> Outcome<PathBuf> {
    let path = path.trim();
    let full = match (path.strip_prefix('~'), std::env::home_dir()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    };
    if full.is_absolute() { Ok(full) } else { Err(Error::Refused("경로는 /나 ~로 시작해야 한다".to_owned())) }
}

/// 숨김 파일을 뺀 폴더 안의 것. 이름 순서로.
fn listing(dir: &Path) -> Outcome<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(failed(dir))? {
        let entry = entry.map_err(failed(dir))?;
        if !entry.file_name().to_string_lossy().starts_with('.') {
            out.push(entry.path());
        }
    }
    out.sort();
    Ok(out)
}

/// 모든 Page를 `path`에 내보내고 그 수를 돌려준다. 있던 파일을 덮어쓰지 않도록 빈 폴더에만 쓴다.
pub fn export(vault: &mut Vault, path: &str) -> Outcome<usize> {
    let dir = folder(path)?;
    if dir.exists() && !listing(&dir)?.is_empty() {
        return Err(Error::Refused("비어 있지 않은 폴더에는 내보낼 수 없다".to_owned()));
    }
    fs::create_dir_all(&dir).map_err(failed(&dir))?;
    let folders = vault.tree(tree::folders)?;
    let mut used = HashSet::new();
    let pages = vault.pages()?;
    for page in &pages {
        let homes = vault.tree(|db| tree::folders_of(db, &page.id))?;
        let file = File {
            name: page.name.clone(),
            folders: folders.iter().filter(|(id, _)| homes.contains(id)).map(|(_, path)| path.clone()).collect(),
            body: vault.load(&page.id)?.to_text(),
        };
        let path = dir.join(file_name(&page.name, &mut used));
        fs::write(&path, write(&file)).map_err(failed(&path))?;
    }
    Ok(pages.len())
}

/// `path`의 `.md` 파일을 모두 Page로 만들고 그 수를 돌려준다. 하나라도 읽지 못하면 아무것도
/// 가져오지 않는다. 이름이 겹치면 있던 Page를 두고 새 이름에 번호를 붙인다.
pub fn import(vault: &mut Vault, path: &str) -> Outcome<usize> {
    let mut files = Vec::new();
    for path in listing(&folder(path)?)? {
        if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
            let text = fs::read_to_string(&path).map_err(failed(&path))?;
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            files.push((path.display().to_string(), read(&text, &stem)));
        }
    }
    if files.is_empty() {
        return Err(Error::Refused("가져올 .md 파일이 없다".to_owned()));
    }
    vault.together(|vault| {
        for (path, file) in &files {
            add(vault, file).map_err(|e| match e {
                Error::Refused(reason) => Error::Refused(format!("{path}: {reason}")),
                e => e,
            })?;
        }
        Ok(files.len())
    })
}

fn add(vault: &mut Vault, file: &File) -> Outcome<()> {
    let mut homes = Vec::new();
    for path in &file.folders {
        homes.push(Place { folder: vault.tree(|db| tree::folder_at(db, path))?, section: None });
    }
    let name = vault.free_name(&file.name)?;
    let page = vault.create_page(&name, homes.first().unwrap_or(&Place::root()))?;
    for home in homes.iter().skip(1) {
        vault.tree(|db| tree::add_page(db, &page.id, home))?;
    }
    let mut outline = Outline::default();
    outline.update(&file.body, &mut Removed::default());
    vault.save(&page.id, &outline)?;
    Ok(())
}

/// 어느 운영체제에서나 쓸 수 있고 겹치지 않는 파일 이름.
fn file_name(name: &str, used: &mut HashSet<String>) -> String {
    const LONGEST: usize = 200; // 바이트. 번호와 확장자를 붙여도 파일 시스템의 한도를 넘지 않는다.
    let safe = name.replace(|c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c), "_");
    let mut base = safe.trim_end_matches(['.', ' ']);
    while base.len() > LONGEST {
        base = &base[..base.floor_char_boundary(base.len() - 1)];
    }
    let base = if base.is_empty() || base.starts_with('.') { format!("_{base}") } else { base.to_owned() };
    let mut free = base.clone();
    let mut n = 2;
    while !used.insert(name_key(&free)) {
        free = format!("{base} ({n})");
        n += 1;
    }
    format!("{free}.md")
}

fn write(file: &File) -> String {
    let quote = |text: &str| serde_json::Value::from(text).to_string();
    let mut out = format!("---\nname: {}\n", quote(&file.name));
    if file.folders.is_empty() {
        out += "folders: []\n";
    } else {
        out += "folders:\n";
        for path in &file.folders {
            let path: Vec<String> = path.iter().map(|n| n.replace('\\', r"\\").replace('/', r"\/")).collect();
            out += &format!("  - {}\n", quote(&path.join("/")));
        }
    }
    format!("{out}---\n{}\n", file.body)
}

/// 내보낸 것과 같은 front matter가 없으면 글 전체가 본문이고, 파일 이름 `stem`이 Page의 이름이다.
fn read(text: &str, stem: &str) -> File {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut file = File { name: stem.to_owned(), folders: Vec::new(), body: String::new() };
    // 다른 앱의 front matter나 구분선이면 읽지 못한 줄을 버리지 않고 본문으로 남긴다.
    let ours = |head: &str| {
        head.starts_with("name:")
            && head.lines().all(|l| ["name:", "folders:", "  - "].iter().any(|start| l.starts_with(start)))
    };
    let front = text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n"));
    let (head, body) = front.filter(|(head, _)| ours(head)).unwrap_or(("", &text));
    let unquote = |value: &str| serde_json::from_str(value.trim()).unwrap_or_else(|_| value.trim().to_owned());
    let mut in_folders = false;
    for line in head.lines() {
        if let Some(name) = line.strip_prefix("name:") {
            file.name = unquote(name);
        } else if let Some(path) = line.trim_start().strip_prefix("- ").filter(|_| in_folders) {
            file.folders.push(split_path(&unquote(path)));
            continue;
        }
        in_folders = line.starts_with("folders:");
    }
    file.body = body.strip_suffix('\n').unwrap_or(body).to_owned();
    file
}

fn split_path(path: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        match c {
            '/' => out.push(String::new()),
            '\\' => out.last_mut().unwrap().extend(chars.next()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out.retain(|name| !name.trim().is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(dir: &Path, name: &str) -> Vault {
        Vault::open(&dir.join(name)).unwrap()
    }
    fn add_text(vault: &mut Vault, name: &str, folders: &[&[&str]], body: &str) {
        let folders = folders.iter().map(|p| p.iter().map(|n| (*n).to_owned()).collect()).collect();
        add(vault, &File { name: name.to_owned(), folders, body: body.to_owned() }).unwrap();
    }
    /// Page마다 이름, 소속 Folder의 경로, 본문.
    fn everything(vault: &mut Vault) -> Vec<(String, Vec<Vec<String>>, String)> {
        let folders = vault.tree(tree::folders).unwrap();
        let mut out = Vec::new();
        for page in vault.pages().unwrap() {
            let homes = vault.tree(|db| tree::folders_of(db, &page.id)).unwrap();
            let mut paths: Vec<_> = folders.iter().filter(|(id, _)| homes.contains(id)).map(|(_, p)| p.clone()).collect();
            paths.sort();
            out.push((page.name, paths, vault.load(&page.id).unwrap().to_text()));
        }
        out
    }

    #[test]
    fn an_exported_vault_comes_back_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let mut from = vault(dir.path(), "a.db");
        add_text(&mut from, "회의: \"12/1\"", &[&["일", "회의/기록"], &["보관\\"]], "- # 하나\n  - 둘\n    이어서\n\n    ---\n- ");
        add_text(&mut from, "a?b", &[], "- [[a*b]]");
        add_text(&mut from, "a*b", &[&["일"]], "- 글");
        let out = dir.path().join("out");
        assert_eq!(export(&mut from, out.to_str().unwrap()).unwrap(), 3);
        let names: Vec<_> = listing(&out).unwrap().iter().map(|p| p.file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["a_b (2).md", "a_b.md", "회의_ _12_1_.md"]);
        let text = fs::read_to_string(out.join("a_b.md")).unwrap();
        assert_eq!(text, "---\nname: \"a*b\"\nfolders:\n  - \"일\"\n---\n- 글\n");
        assert!(export(&mut from, out.to_str().unwrap()).is_err());

        let mut to = vault(dir.path(), "b.db");
        assert_eq!(import(&mut to, out.to_str().unwrap()).unwrap(), 3);
        assert_eq!(everything(&mut to), everything(&mut from));

        // 다시 가져오면 있던 Page는 그대로 두고 번호를 붙인다. Folder는 있던 것을 쓴다.
        import(&mut to, out.to_str().unwrap()).unwrap();
        assert_eq!(to.pages().unwrap().len(), 6);
        assert!(to.page_named("a?b (2)").unwrap().is_some());
        assert_eq!(to.tree(tree::folders).unwrap().len(), 3);
    }

    #[test]
    fn other_front_matter_stays_in_the_text() {
        for text in ["---\n첫 문단\n---\n둘째 문단", "---\nname: a\ntags: b\n---\n글"] {
            let file = read(text, "파일");
            assert_eq!((file.name.as_str(), file.body.as_str()), ("파일", text));
        }
    }

    #[test]
    fn a_failed_import_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut to = vault(dir.path(), "a.db");
        let from = dir.path().join("in");
        fs::create_dir(&from).unwrap();
        assert!(import(&mut to, from.to_str().unwrap()).is_err());
        fs::write(from.join("가.md"), "그냥 글\n").unwrap();
        fs::write(from.join("나.md"), "---\nname: \"[[안 됨]]\"\n---\n- 글\n").unwrap();
        assert!(import(&mut to, from.to_str().unwrap()).is_err());
        assert_eq!(to.pages().unwrap(), []);
        fs::remove_file(from.join("나.md")).unwrap();
        import(&mut to, from.to_str().unwrap()).unwrap();
        assert_eq!(everything(&mut to), [("가".to_owned(), vec![], "- 그냥 글".to_owned())]);
        assert!(import(&mut to, "in").is_err());
    }
}
