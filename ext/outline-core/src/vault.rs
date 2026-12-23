//! SQLite 파일 하나로 된 Vault.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

use rusqlite::{Connection, OptionalExtension, Result, params};

use crate::outline::{Block, Outline, new_id};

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
];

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
            .query_row("SELECT id, name FROM page WHERE id = ?1", [id], page)
            .optional()
    }

    pub fn first_page(&self) -> Result<Option<Page>> {
        self.db
            .query_row("SELECT id, name FROM page ORDER BY id LIMIT 1", [], page)
            .optional()
    }

    pub fn create_page(&self, name: &str) -> Result<Page> {
        let page = Page { id: new_id(), name: name.to_owned() };
        self.db
            .execute("INSERT INTO page (id, name) VALUES (?1, ?2)", params![page.id, page.name])?;
        Ok(page)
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
        let tx = self.db.transaction()?;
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
            "INSERT INTO page (id, name) VALUES ('p', '메모');
             INSERT INTO block (id, page_id, position, text) VALUES ('b', 'p', 0, '있던 글');
             PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(db);
        for _ in 0..2 {
            let vault = Vault::open(&path).unwrap();
            assert_eq!(vault.load("p").unwrap().to_text(), "- 있던 글");
        }
    }

    #[test]
    fn a_page_survives_reopening_with_its_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("새 폴더/메모.db");
        let mut vault = Vault::open(&path).unwrap();
        let page = vault.create_page("메모").unwrap();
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
        let page = vault.create_page("메모").unwrap();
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
        let page = vault.create_page("메모").unwrap();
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
}
