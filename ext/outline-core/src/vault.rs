//! SQLite 파일 하나로 된 Vault.

use std::{
    collections::{HashMap, HashSet},
    fmt, fs,
    path::Path,
};

use unicode_normalization::UnicodeNormalization;
use rusqlite::{Connection, OptionalExtension, Result, functions::FunctionFlags, params, params_from_iter};

use crate::{
    outline::{Block, Outline, new_id},
    syntax::page_links,
    tree::{self, Place},
};

/// Vault의 구조를 한 단계씩 만든다. `user_version`은 지금까지 적용한 단계의 수다.
/// 이미 쓰고 있는 Vault가 있으므로 있던 단계는 고치지 않고 뒤에 더한다.
const MIGRATIONS: &[&str] = &[
    "
CREATE TABLE page (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL
);
CREATE TABLE block (
    id TEXT PRIMARY KEY,
    page_id TEXT NOT NULL REFERENCES page (id),
    parent_id TEXT REFERENCES block (id) DEFERRABLE INITIALLY DEFERRED,
    position INTEGER NOT NULL,
    text TEXT NOT NULL
);
CREATE INDEX block_page ON block (page_id);
",
    "ALTER TABLE block ADD COLUMN folded INTEGER NOT NULL DEFAULT 0;",
    "
ALTER TABLE page ADD COLUMN key TEXT NOT NULL DEFAULT '';
UPDATE page SET key = name_key(name);
CREATE UNIQUE INDEX page_key ON page (key);
",
    "
CREATE TABLE folder (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    by_name INTEGER NOT NULL DEFAULT 0,
    open INTEGER NOT NULL DEFAULT 1
);
INSERT INTO folder (id, name) VALUES ('root', '');
CREATE TABLE section (
    id TEXT PRIMARY KEY,
    folder_id TEXT NOT NULL REFERENCES folder (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    position INTEGER NOT NULL
);
CREATE TABLE item (
    id TEXT PRIMARY KEY,
    folder_id TEXT NOT NULL REFERENCES folder (id) ON DELETE CASCADE,
    section_id TEXT REFERENCES section (id) ON DELETE SET NULL,
    position INTEGER NOT NULL,
    page_id TEXT REFERENCES page (id) ON DELETE CASCADE,
    child_id TEXT UNIQUE REFERENCES folder (id) ON DELETE CASCADE,
    CHECK ((page_id IS NULL) <> (child_id IS NULL)),
    UNIQUE (folder_id, page_id)
);
INSERT INTO item (id, folder_id, position, page_id)
    SELECT id, 'root', row_number() OVER (ORDER BY id) - 1, id FROM page;
",
    "
CREATE TABLE page_link (
    block_id TEXT NOT NULL REFERENCES block (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    PRIMARY KEY (block_id, key)
) WITHOUT ROWID;
CREATE INDEX page_link_key ON page_link (key);
INSERT INTO page_link SELECT DISTINCT block.id, value FROM block, json_each(link_keys(block.text));
CREATE TRIGGER block_link_insert AFTER INSERT ON block BEGIN
    INSERT INTO page_link SELECT DISTINCT new.id, value FROM json_each(link_keys(new.text));
END;
CREATE TRIGGER block_link_update AFTER UPDATE OF text ON block WHEN old.text <> new.text BEGIN
    DELETE FROM page_link WHERE block_id = new.id;
    INSERT INTO page_link SELECT DISTINCT new.id, value FROM json_each(link_keys(new.text));
END;
",
    "
ALTER TABLE page ADD COLUMN deleted_at INTEGER;
DROP INDEX page_key;
CREATE UNIQUE INDEX page_key ON page (key) WHERE deleted_at IS NULL;
",
    "
CREATE VIRTUAL TABLE block_search USING fts5 (text, content = 'block', tokenize = 'trigram');
INSERT INTO block_search (block_search) VALUES ('rebuild');
CREATE TRIGGER block_search_insert AFTER INSERT ON block BEGIN
    INSERT INTO block_search (rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER block_search_delete AFTER DELETE ON block BEGIN
    INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', old.rowid, old.text);
END;
CREATE TRIGGER block_search_update AFTER UPDATE OF text ON block WHEN old.text <> new.text BEGIN
    INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', old.rowid, old.text);
    INSERT INTO block_search (rowid, text) VALUES (new.rowid, new.text);
END;
",
    "
CREATE TABLE plugin_data (
    plugin TEXT NOT NULL,
    target TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (plugin, target, key)
) WITHOUT ROWID;
CREATE TRIGGER page_data_delete AFTER DELETE ON page BEGIN
    DELETE FROM plugin_data WHERE target = old.id;
END;
",
];

/// 검색 결과로 보여 줄 Block의 최대 수.
const SEARCH_LIMIT: u32 = 200;

/// 지운 Page를 휴지통에 두는 시간(밀리초).
pub const TRASH_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// 휴지통에 있는 Page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trashed {
    pub page: Page,
    pub deleted_at: i64,
}

/// 이름을 비교할 때 쓰는 모양. 대소문자와 앞뒤 공백만 다른 이름은 같은 이름이다.
pub fn name_key(name: &str) -> String {
    name.trim().nfc().collect::<String>().to_lowercase()
}

/// Page 이름으로 쓸 수 있게 앞뒤 공백을 뗀 이름.
fn valid_name(name: &str) -> Outcome<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Refused("이름을 써야 한다".to_owned()));
    }
    if name.contains("[[") || name.contains("]]") || name.contains(['\n', '\r']) {
        return Err(Error::Refused("이름에 [[, ]], 줄바꿈은 쓸 수 없다".to_owned()));
    }
    // `[[a]]]`에서는 이름이 어디서 끝나는지 알 수 없다.
    if name.ends_with(']') {
        return Err(Error::Refused("이름은 ]로 끝날 수 없다".to_owned()));
    }
    Ok(name)
}

#[derive(Debug)]
pub enum Error {
    Db(rusqlite::Error),
    /// 할 수 없는 일. 사용자에게 보여 줄 이유다.
    Refused(String),
}

pub type Outcome<T> = std::result::Result<T, Error>;

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(e) => e.fmt(f),
            Self::Refused(reason) => f.write_str(reason),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: String,
    pub name: String,
}

/// 저장된 Block 한 줄.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    parent: Option<String>,
    position: u32,
    text: String,
    folded: bool,
}

pub struct Vault {
    db: Connection,
}

impl Vault {
    /// `path`의 Vault를 연다. 없으면 만든다.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            // 실패하면 바로 아래에서 파일을 열 때 드러난다.
            let _ = fs::create_dir_all(dir);
        }
        let mut db = Connection::open(path)?;
        db.pragma_update(None, "foreign_keys", true)?;
        let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
        db.create_scalar_function("name_key", 1, flags, |c| Ok(name_key(&c.get::<String>(0)?)))?;
        // Page Link를 뽑는 규칙은 트리거에서도 쓴다.
        db.create_scalar_function("link_keys", 1, flags, |c| {
            let text: String = c.get(0)?;
            let keys: Vec<String> = page_links(&text).into_iter().map(|r| name_key(&text[r])).collect();
            Ok(serde_json::json!(keys).to_string())
        })?;
        let applied: usize = db.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))? as usize;
        if applied < MIGRATIONS.len() {
            let tx = db.transaction()?;
            for step in &MIGRATIONS[applied..] {
                tx.execute_batch(step)?;
            }
            tx.pragma_update(None, "user_version", MIGRATIONS.len() as u32)?;
            tx.commit()?;
        }
        Ok(Vault { db })
    }

    pub fn page(&self, id: &str) -> Result<Option<Page>> {
        self.db
            .query_row("SELECT id, name FROM page WHERE id = ?1 AND deleted_at IS NULL", [id], page)
            .optional()
    }

    pub fn first_page(&self) -> Result<Option<Page>> {
        self.db
            .query_row("SELECT id, name FROM page WHERE deleted_at IS NULL ORDER BY id LIMIT 1", [], page)
            .optional()
    }

    /// 같은 이름으로 보는 Page.
    pub fn page_named(&self, name: &str) -> Result<Option<Page>> {
        self.db
            .query_row("SELECT id, name FROM page WHERE key = ?1 AND deleted_at IS NULL", [name_key(name)], page)
            .optional()
    }

    /// 여러 일을 모두 하거나 하나도 하지 않는다.
    pub fn together<T>(&mut self, action: impl FnOnce(&mut Self) -> Outcome<T>) -> Outcome<T> {
        self.db.execute_batch("BEGIN IMMEDIATE")?;
        let done = action(self);
        let kept = done.and_then(|done| Ok(self.db.execute_batch("COMMIT").map(|()| done)?));
        // 커밋하지 못한 채로 두면 그 뒤의 저장이 모두 앱을 닫을 때 사라진다.
        if !self.db.is_autocommit() {
            self.db.execute_batch("ROLLBACK")?;
        }
        kept
    }

    /// Folder 트리를 한꺼번에 읽거나 고친다. 실패하면 아무것도 바뀌지 않는다.
    pub fn tree<T, E: From<rusqlite::Error>>(
        &mut self,
        action: impl FnOnce(&Connection) -> std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        let tx = self.db.savepoint()?;
        let done = action(&tx)?;
        tx.commit()?;
        Ok(done)
    }

    /// `name`이라는 Page를 만들어 `place`의 맨 아래에 넣는다. 이미 있으면 그 Page다.
    pub fn create_page(&mut self, name: &str, place: &Place) -> Outcome<Page> {
        let name = valid_name(name)?;
        if let Some(page) = self.page_named(name)? {
            return Ok(page);
        }
        let page = Page { id: new_id(), name: name.to_owned() };
        self.tree(|db| {
            db.execute(
                "INSERT INTO page (id, name, key) VALUES (?1, ?2, ?3)",
                params![page.id, page.name, name_key(name)],
            )?;
            tree::add_page(db, &page.id, place)?;
            Ok(page)
        })
    }

    /// `name`에 ` (2)`처럼 번호를 붙여, 쓰지 않는 이름으로 만든다.
    pub fn free_name(&self, name: &str) -> Result<String> {
        let mut free = name.to_owned();
        let mut n = 2;
        while self.page_named(&free)?.is_some() {
            free = format!("{name} ({n})");
            n += 1;
        }
        Ok(free)
    }

    /// Page를 휴지통으로 옮긴다. 들어 있던 Folder는 되살릴 때를 위해 기억한다.
    pub fn trash(&self, id: &str, now: i64) -> Result<()> {
        self.db.execute("UPDATE page SET deleted_at = ?2 WHERE id = ?1", params![id, now])?;
        Ok(())
    }

    /// 휴지통의 Page. 나중에 지운 것부터.
    pub fn trashed(&self) -> Result<Vec<Trashed>> {
        self.db
            .prepare("SELECT id, name, deleted_at FROM page WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC")?
            .query_map([], |r| Ok(Trashed { page: page(r)?, deleted_at: r.get(2)? }))?
            .collect()
    }

    /// 휴지통에서 되살린다. 그사이 같은 이름의 Page가 생겼으면 이름에 번호를 붙인다.
    pub fn restore(&mut self, id: &str) -> Result<()> {
        let name: String = self.db.query_row("SELECT name FROM page WHERE id = ?1", [id], |r| r.get(0))?;
        let name = self.free_name(&name)?;
        self.tree(|db| {
            db.execute(
                "UPDATE page SET deleted_at = NULL, name = ?2, key = ?3 WHERE id = ?1",
                [id, &name, &name_key(&name)],
            )?;
            tree::settle(db, id)
        })
    }

    /// 휴지통에 둔 지 30일이 지난 Page를 영구 삭제한다.
    pub fn purge(&mut self, now: i64) -> Result<()> {
        self.tree(|db| {
            let old = "SELECT id FROM page WHERE deleted_at <= ?1";
            db.execute(&format!("DELETE FROM block WHERE page_id IN ({old})"), [now - TRASH_MS])?;
            db.execute(&format!("DELETE FROM page WHERE id IN ({old})"), [now - TRASH_MS])?;
            Ok(())
        })
    }

    /// Plugin이 `target`(Page의 ID)에 적어 둔 값.
    pub fn data(&self, plugin: &str, target: &str, key: &str) -> Result<Option<String>> {
        self.db
            .prepare_cached("SELECT value FROM plugin_data WHERE plugin = ?1 AND target = ?2 AND key = ?3")?
            .query_row([plugin, target, key], |r| r.get(0))
            .optional()
    }

    /// Plugin의 값을 적는다. `None`이면 지운다.
    pub fn set_data(&self, plugin: &str, target: &str, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.db.execute(
                "INSERT INTO plugin_data VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT DO UPDATE SET value = excluded.value",
                [plugin, target, key, value],
            ),
            None => self.db.execute(
                "DELETE FROM plugin_data WHERE plugin = ?1 AND target = ?2 AND key = ?3",
                [plugin, target, key],
            ),
        }?;
        Ok(())
    }

    /// 띄어 쓴 말이 모두 든 Block. 나중에 만든 것부터.
    pub fn search(&self, query: &str) -> Result<Vec<Found>> {
        // 색인은 세 글자부터 찾을 수 있다. 한국어에서 흔한 짧은 말은 그대로 훑는다.
        let (long, short): (Vec<&str>, Vec<&str>) =
            query.split_whitespace().partition(|word| word.chars().count() >= 3);
        if long.is_empty() && short.is_empty() {
            return Ok(Vec::new());
        }
        let mut wanted = Vec::new();
        let mut values: Vec<String> = Vec::new();
        if !long.is_empty() {
            let phrases: Vec<String> = long.iter().map(|w| format!("\"{}\"", w.replace('"', "\"\""))).collect();
            values.push(phrases.join(" AND "));
            wanted.push("block.rowid IN (SELECT rowid FROM block_search WHERE block_search MATCH ?)");
        }
        for word in short {
            let word = word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            values.push(format!("%{word}%"));
            wanted.push("block.text LIKE ? ESCAPE '\\'");
        }
        let sql = format!(
            "SELECT page.id, page.name, block.id, block.text
             FROM block JOIN page ON page.id = block.page_id
             WHERE page.deleted_at IS NULL AND {}
             ORDER BY block.id DESC LIMIT {SEARCH_LIMIT}",
            wanted.join(" AND "),
        );
        self.db.prepare_cached(&sql)?.query_map(params_from_iter(values), found)?.collect()
    }

    pub fn pages(&self) -> Result<Vec<Page>> {
        self.db
            .prepare_cached("SELECT id, name FROM page WHERE deleted_at IS NULL ORDER BY key")?
            .query_map([], page)?
            .collect()
    }

    /// ID로 찾은 Block. 휴지통에 있으면 없는 것이다.
    pub fn block(&self, id: &str) -> Result<Option<Found>> {
        self.db
            .prepare_cached(
                "SELECT page.id, page.name, block.id, block.text
                 FROM block JOIN page ON page.id = block.page_id
                 WHERE block.id = ?1 AND page.deleted_at IS NULL",
            )?
            .query_row([id], found)
            .optional()
    }

    /// `name`을 가리키는 Block. Page 이름 순서로.
    pub fn backlinks(&self, name: &str) -> Result<Vec<Found>> {
        self.db
            .prepare_cached(
                "SELECT page.id, page.name, block.id, block.text
                 FROM page_link
                 JOIN block ON block.id = page_link.block_id
                 JOIN page ON page.id = block.page_id
                 WHERE page_link.key = ?1 AND page.deleted_at IS NULL
                 ORDER BY page.key, block.position",
            )?
            .query_map([name_key(name)], found)?
            .collect()
    }

    /// 이름을 바꾸고, 이 Page를 가리키던 모든 Page Link를 새 이름으로 고친다.
    pub fn rename_page(&mut self, id: &str, name: &str) -> Outcome<()> {
        let name = valid_name(name)?;
        if self.page_named(name)?.is_some_and(|page| page.id != id) {
            return Err(Error::Refused("같은 이름의 Page가 이미 있다".to_owned()));
        }
        self.tree(|db| {
            let old: String = db.query_row("SELECT key FROM page WHERE id = ?1", [id], |r| r.get(0))?;
            db.execute("UPDATE page SET name = ?2, key = ?3 WHERE id = ?1", params![id, name, name_key(name)])?;
            let linking: Vec<(String, String)> = db
                .prepare("SELECT id, text FROM block JOIN page_link ON block_id = id WHERE key = ?1")?
                .query_map([&old], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_>>()?;
            for (block, mut text) in linking {
                for link in page_links(&text).into_iter().rev() {
                    if name_key(&text[link.clone()]) == old {
                        text.replace_range(link, name);
                    }
                }
                db.execute("UPDATE block SET text = ?2 WHERE id = ?1", [block, text])?;
            }
            Ok(())
        })
    }

    pub fn load(&self, page: &str) -> Result<Outline> {
        let mut children: HashMap<Option<String>, Vec<Block>> = HashMap::new();
        let mut select = self.db.prepare_cached(
            "SELECT parent_id, id, text, folded FROM block WHERE page_id = ?1 ORDER BY position",
        )?;
        let rows = select.query_map([page], |r| {
            Ok((r.get(0)?, Block { id: r.get(1)?, depth: 0, text: r.get(2)?, folded: r.get(3)? }))
        })?;
        for row in rows {
            let (parent, block) = row?;
            children.entry(parent).or_default().push(block);
        }
        let mut blocks = Vec::new();
        let mut stack: Vec<(usize, Block)> = Vec::new();
        let mut push = |stack: &mut Vec<_>, depth, parent| {
            let next = children.remove(&parent).unwrap_or_default();
            stack.extend(next.into_iter().rev().map(|b| (depth, b)));
        };
        push(&mut stack, 0, None);
        while let Some((depth, block)) = stack.pop() {
            push(&mut stack, depth + 1, Some(block.id.clone()));
            blocks.push(Block { depth, ..block });
        }
        Ok(Outline::new(blocks))
    }

    /// `page`의 Block을 `outline`대로 맞춘다. 바뀐 것만 쓴다.
    pub fn save(&mut self, page: &str, outline: &Outline) -> Result<()> {
        let tx = self.db.savepoint()?;
        {
            let mut select = tx.prepare_cached(
                "SELECT id, parent_id, position, text, folded FROM block WHERE page_id = ?1",
            )?;
            let saved: HashMap<String, Row> = select
                .query_map([page], |r| {
                    let row = Row {
                        parent: r.get(1)?,
                        position: r.get(2)?,
                        text: r.get(3)?,
                        folded: r.get(4)?,
                    };
                    Ok((r.get(0)?, row))
                })?
                .collect::<Result<_>>()?;
            let mut write = tx.prepare_cached(
                "INSERT INTO block (id, page_id, parent_id, position, text, folded)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (id) DO UPDATE SET
                     parent_id = excluded.parent_id, position = excluded.position,
                     text = excluded.text, folded = excluded.folded",
            )?;
            let rows = rows(outline);
            for (id, row) in &rows {
                if saved.get(*id) != Some(row) {
                    write.execute(params![id, page, row.parent, row.position, row.text, row.folded])?;
                }
            }
            let kept: HashSet<&str> = rows.iter().map(|(id, _)| *id).collect();
            let mut delete = tx.prepare_cached("DELETE FROM block WHERE id = ?1")?;
            for id in saved.keys().filter(|id| !kept.contains(id.as_str())) {
                delete.execute([id])?;
            }
        }
        tx.commit()
    }
}

/// 찾은 Block과 그 Page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub page: Page,
    pub block: String,
    pub text: String,
}

fn found(row: &rusqlite::Row<'_>) -> Result<Found> {
    Ok(Found { page: page(row)?, block: row.get(2)?, text: row.get(3)? })
}

fn page(row: &rusqlite::Row<'_>) -> Result<Page> {
    Ok(Page { id: row.get(0)?, name: row.get(1)? })
}

/// 깊이로 놓인 Block들을 부모와 형제 사이 순서로 바꾼다. 부모는 앞에 있는 Block
/// 가운데 자기보다 얕은 가장 가까운 것이다.
fn rows(outline: &Outline) -> Vec<(&str, Row)> {
    let mut path: Vec<(usize, &str, u32)> = Vec::new(); // 깊이, ID, 지금까지의 자식 수
    let mut roots = 0;
    outline
        .blocks()
        .iter()
        .map(|b| {
            while path.last().is_some_and(|(depth, ..)| *depth >= b.depth) {
                path.pop();
            }
            let (parent, count) = match path.last_mut() {
                Some((_, id, count)) => (Some((*id).to_owned()), count),
                None => (None, &mut roots),
            };
            let position = *count;
            *count += 1;
            path.push((b.depth, &b.id, 0));
            (b.id.as_str(), Row { parent, position, text: b.text.clone(), folded: b.folded })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::Removed;

    /// 처음 단계만 적용한 Vault를 지금 앱으로 연다.
    #[test]
    fn a_vault_from_the_first_version_opens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(MIGRATIONS[0]).unwrap();
        db.execute_batch(
            "INSERT INTO page (id, name) VALUES ('p', '메모'), ('q', '일기');
             INSERT INTO block (id, page_id, position, text) VALUES ('b', 'p', 0, '있던 글'), ('c', 'q', 0, '[[메모]]를 본다');
             PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(db);
        for _ in 0..2 {
            let mut vault = Vault::open(&path).unwrap();
            assert_eq!(vault.load("p").unwrap().to_text(), "- 있던 글");
            assert_eq!(shown(&mut vault), ["메모", "일기"]);
            assert_eq!(vault.backlinks("메모").unwrap()[0].block, "c");
            assert_eq!(vault.search("있던 글").unwrap()[0].block, "b");
            assert_eq!(vault.search("[[메모").unwrap()[0].block, "c");
        }
    }

    #[test]
    fn names_differing_in_case_and_outer_spaces_are_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let page = vault.create_page("  Rust 메모 ", &Place::root()).unwrap();
        assert_eq!(page.name, "Rust 메모");
        assert_eq!(vault.create_page("rust 메모", &Place::root()).unwrap(), page);
        let other = vault.create_page("Rust  메모", &Place::root()).unwrap(); // 가운데 공백은 다른 이름이다
        assert!(matches!(vault.rename_page(&other.id, "RUST 메모"), Err(Error::Refused(_))));
        vault.rename_page(&page.id, "RUST 메모").unwrap();
        let names: Vec<_> = vault.tree(tree::rows).unwrap().into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["RUST 메모", "Rust  메모"]);
        for name in ["", "  ", "가[[나", "가]]", "가\n나"] {
            assert!(matches!(vault.create_page(name, &Place::root()), Err(Error::Refused(_))), "{name:?}");
        }
    }

    #[test]
    fn links_follow_a_renamed_page() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let old = vault.create_page("옛 이름", &Place::root()).unwrap();
        let page = vault.create_page("메모", &Place::root()).unwrap();
        let mut outline = Outline::default();
        outline.update("- [[옛 이름]] [[다른 것]] `[[옛 이름]]`\n- [[ 옛 이름 ]]", &mut Removed::default());
        vault.save(&page.id, &outline).unwrap();
        vault.rename_page(&old.id, "새 이름").unwrap();
        let text = vault.load(&page.id).unwrap().to_text();
        assert_eq!(text, "- [[새 이름]] [[다른 것]] `[[옛 이름]]`\n- [[새 이름]]");
        vault.rename_page(&old.id, "또").unwrap();
        assert!(vault.load(&page.id).unwrap().to_text().starts_with("- [[또]] "));
    }

    #[test]
    fn a_trashed_page_frees_its_name_and_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let work = vault.tree(|db| tree::create_folder(db, "일", &Place::root())).unwrap();
        let old = vault.create_page("메모", &at(&work, None)).unwrap();
        let gone = vault.create_page("옛것", &Place::root()).unwrap();
        let mut outline = Outline::default();
        outline.update("- 글\n  - [[메모]]", &mut Removed::default());
        vault.save(&gone.id, &outline).unwrap();
        assert_eq!(vault.backlinks(" 메모").unwrap()[0].text, "[[메모]]");
        vault.trash(&old.id, 1000).unwrap();
        vault.trash(&gone.id, 0).unwrap();
        assert_eq!(shown(&mut vault), ["일/"]);
        assert_eq!(vault.backlinks("메모").unwrap(), []);
        assert_eq!(vault.page_named("메모").unwrap(), None);
        vault.create_page("메모", &Place::root()).unwrap();
        vault.purge(TRASH_MS - 1).unwrap();
        assert_eq!(vault.trashed().unwrap().len(), 2);
        vault.purge(TRASH_MS).unwrap();
        assert_eq!(vault.trashed().unwrap(), [Trashed { page: old.clone(), deleted_at: 1000 }]);
        vault.restore(&old.id).unwrap();
        assert_eq!(shown(&mut vault), ["일/", " 메모 (2)", "메모"]);
    }

    #[test]
    fn a_failed_commit_is_rolled_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.db");
        let mut vault = Vault::open(&path).unwrap();
        vault.db.pragma_update(None, "journal_mode", "DELETE").unwrap();
        vault.db.busy_timeout(std::time::Duration::from_millis(10)).unwrap();
        let reader = Connection::open(&path).unwrap();
        reader.execute_batch("BEGIN; SELECT count(*) FROM page").unwrap();
        let mut read = reader.prepare("SELECT id FROM folder").unwrap();
        let mut rows = read.query([]).unwrap();
        rows.next().unwrap();
        assert!(vault.together(|vault| vault.create_page("가", &Place::root())).is_err());
        drop(rows);
        drop(read);
        reader.execute_batch("COMMIT").unwrap();
        vault.create_page("나", &Place::root()).unwrap();
        drop(vault);
        let names: Vec<_> = Vault::open(&path).unwrap().pages().unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["나"]);
    }

    #[test]
    fn names_match_however_they_are_composed() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let page = vault.create_page("\u{1100}\u{1161}", &Place::root()).unwrap();
        assert_eq!(vault.page_named("\u{ac00}").unwrap(), Some(page));
        assert!(matches!(vault.create_page("배열 a[0]", &Place::root()), Err(Error::Refused(_))));
    }

    #[test]
    fn search_follows_edits() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let page = vault.create_page("메모", &Place::root()).unwrap();
        let mut outline = Outline::default();
        outline.update("- 새 메모장을 샀다\n- 100% _확실_한 Rust 이야기", &mut Removed::default());
        vault.save(&page.id, &outline).unwrap();
        let texts = |vault: &Vault, query: &str| -> Vec<String> {
            vault.search(query).unwrap().into_iter().map(|f| f.text).collect()
        };
        for query in ["메모", "메모장", "메모장을", "장을 새", "샀다"] {
            assert_eq!(texts(&vault, query), ["새 메모장을 샀다"], "{query}");
        }
        for query in ["RUST", "0%", "_확", "rust 이야기", "확실_한"] {
            assert_eq!(texts(&vault, query).len(), 1, "{query}");
        }
        for query in ["", "  ", "메모지", "\"", "%%", "메모 rust"] {
            assert_eq!(texts(&vault, query), [""; 0], "{query}");
        }
        outline.update("- 새 공책을 샀다", &mut Removed::default());
        vault.save(&page.id, &outline).unwrap();
        assert_eq!(texts(&vault, "메모장"), [""; 0]);
        assert_eq!(texts(&vault, "공책을").len(), 1);
        vault.trash(&page.id, 0).unwrap();
        assert_eq!(texts(&vault, "공책을"), [""; 0]);
    }

    #[test]
    fn a_page_survives_reopening_with_its_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("새 폴더/메모.db");
        let mut vault = Vault::open(&path).unwrap();
        let page = vault.create_page("메모", &Place::root()).unwrap();
        let mut outline = Outline::default();
        outline.update("- 하나\n  - 둘\n    이어지는 줄\n    - 셋\n  - 넷\n- 다섯", &mut Removed::default());
        outline.fold(1, true);
        vault.save(&page.id, &outline).unwrap();
        drop(vault);

        let mut vault = Vault::open(&path).unwrap();
        assert_eq!(vault.first_page().unwrap(), Some(page.clone()));
        let mut again = vault.load(&page.id).unwrap();
        assert_eq!(again.blocks(), outline.blocks());

        again.update("- 하나\n- 다섯", &mut Removed::default());
        vault.save(&page.id, &again).unwrap();
        let last = vault.load(&page.id).unwrap();
        assert_eq!(last.to_text(), "- 하나\n- 다섯");
        assert_eq!(last.blocks()[1].id, outline.blocks()[4].id);
    }

    #[test]
    fn a_child_of_a_removed_parent_is_saved_under_its_new_parent() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let page = vault.create_page("메모", &Place::root()).unwrap();
        let mut outline = Outline::default();
        outline.update("- 가\n- 나\n  - 다", &mut Removed::default());
        vault.save(&page.id, &outline).unwrap();
        outline.update("- 가\n  - 다", &mut Removed::default());
        vault.save(&page.id, &outline).unwrap();
        assert_eq!(vault.load(&page.id).unwrap().blocks(), outline.blocks());
    }

    #[test]
    fn moved_blocks_with_the_same_text_keep_their_ids() {
        use crate::command::{Command, Position, Selection, apply, run};

        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let page = vault.create_page("메모", &Place::root()).unwrap();
        let mut outline = Outline::default();
        outline.update("- 같음\n  - 자식\n- 같음\n  - 자식", &mut Removed::default());
        vault.save(&page.id, &outline).unwrap();
        let ids: Vec<String> = outline.blocks().iter().map(|b| b.id.clone()).collect();

        let at = Position { line: 2, column: 2 };
        for (command, order) in [(Command::MoveUp, [2, 3, 0, 1]), (Command::Indent, [2, 3, 0, 1])] {
            let text = outline.to_text();
            let change = run(command, &text, &[Selection { anchor: at, head: at }], &[]).unwrap();
            outline.rearrange(&apply(&text, &change.edits), &change.order.unwrap(), &mut Removed::default());
            vault.save(&page.id, &outline).unwrap();
            let saved = vault.load(&page.id).unwrap();
            assert_eq!(saved.blocks(), outline.blocks());
            let now: Vec<&String> = saved.blocks().iter().map(|b| &b.id).collect();
            assert_eq!(now, order.map(|o| &ids[o]), "{command:?}");
        }
    }

    /// 사이드바를 줄마다 `들여쓰기 이름`으로. Folder는 `/`, Section은 `=`를 붙인다.
    fn shown(vault: &mut Vault) -> Vec<String> {
        let mark = |kind| match kind {
            tree::Kind::Page => "",
            tree::Kind::Folder => "/",
            tree::Kind::Section => "=",
        };
        let rows = vault.tree(tree::rows).unwrap();
        rows.iter().map(|r| format!("{}{}{}", " ".repeat(r.depth), r.name, mark(r.kind))).collect()
    }
    fn key(vault: &mut Vault, name: &str) -> String {
        vault.tree(tree::rows).unwrap().into_iter().rfind(|r| r.name == name).unwrap().key
    }
    fn at(folder: &str, section: Option<&str>) -> Place {
        Place { folder: folder.to_owned(), section: section.map(str::to_owned) }
    }

    #[test]
    fn a_page_lives_in_many_folders_or_at_the_root() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        let page = vault.create_page("회의", &Place::root()).unwrap().id;
        let work = vault.tree(|db| tree::create_folder(db, "일", &Place::root())).unwrap();
        let inner = vault.tree(|db| tree::create_folder(db, "안", &at(&work, None))).unwrap();
        for _ in 0..2 {
            vault.tree(|db| tree::add_page(db, &page, &at(&work, None))).unwrap();
        }
        vault.tree(|db| tree::add_page(db, &page, &at(&inner, None))).unwrap();
        assert_eq!(shown(&mut vault), ["일/", " 안/", "  회의", " 회의"]);
        assert!(vault.tree(|db| tree::move_folder(db, &work, &inner)).is_err());

        // Folder를 지우면 안의 Folder는 한 단계 나오고, Page는 다른 Folder에 남는다.
        vault.tree(|db| tree::delete_folder(db, &work)).unwrap();
        assert_eq!(shown(&mut vault), ["안/", " 회의"]);
        vault.tree(|db| tree::delete_folder(db, &inner)).unwrap();
        assert_eq!(shown(&mut vault), ["회의"]);
        assert_eq!(vault.page(&page).unwrap().unwrap().name, "회의");
    }

    #[test]
    fn items_move_through_sections() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(&dir.path().join("v.db")).unwrap();
        for name in ["나", "가"] {
            vault.create_page(name, &Place::root()).unwrap();
        }
        let doing = vault.tree(|db| tree::create_section(db, "진행", tree::ROOT)).unwrap();
        let kept = vault.tree(|db| tree::create_section(db, "보관", tree::ROOT)).unwrap();
        vault.create_page("다", &at(tree::ROOT, Some(&doing))).unwrap();
        assert_eq!(shown(&mut vault), ["나", "가", "진행=", "다", "보관="]);

        let shift = |vault: &mut Vault, name: &str, down| {
            let key = key(vault, name);
            vault.tree(|db| tree::shift(db, &key, down))
        };
        shift(&mut vault, "나", true).unwrap();
        assert_eq!(shown(&mut vault), ["가", "나", "진행=", "다", "보관="]);
        shift(&mut vault, "나", true).unwrap();
        assert_eq!(shown(&mut vault), ["가", "진행=", "나", "다", "보관="]);
        shift(&mut vault, "다", true).unwrap();
        shift(&mut vault, "다", true).unwrap(); // 더 갈 곳이 없다
        assert_eq!(shown(&mut vault), ["가", "진행=", "나", "보관=", "다"]);
        shift(&mut vault, "보관", false).unwrap();
        assert_eq!(shown(&mut vault), ["가", "보관=", "다", "진행=", "나"]);

        vault.tree(|db| tree::delete_section(db, &kept)).unwrap();
        assert_eq!(shown(&mut vault), ["가", "다", "진행=", "나"]);
        vault.tree(|db| tree::sort_by_name(db, tree::ROOT, true)).unwrap();
        assert!(matches!(shift(&mut vault, "다", false), Err(Error::Refused(_))));
        shift(&mut vault, "나", false).unwrap(); // Section은 넘을 수 있다
        assert_eq!(shown(&mut vault), ["가", "나", "다", "진행="]);
    }
}
