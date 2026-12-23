//! Folder와 Section으로 정리한, 사이드바의 트리.
//!
//! Page는 여러 Folder에 들어갈 수 있고, 어디에도 없으면 루트에 있다. Section은 계층이
//! 아니라서 그 안의 항목도 Folder에 직접 들어 있다.

use rusqlite::{Connection, OptionalExtension, Result, params};

use crate::{
    outline::new_id,
    vault::{Error, Outcome, name_key},
};

pub const ROOT: &str = "root";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Page,
    Folder,
    Section,
}

/// 사이드바의 한 줄.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// 이 자리의 ID. 같은 Page도 Folder마다 다르다.
    pub key: String,
    pub kind: Kind,
    /// Page, Folder, Section의 ID.
    pub id: String,
    pub name: String,
    pub depth: usize,
    /// 이 줄이 들어 있는 Folder.
    pub folder: String,
    /// 이 줄이 들어 있는 Section. Section 자신이면 그 ID.
    pub section: Option<String>,
    /// 펼친 Folder인지.
    pub open: bool,
}

/// 새 항목이 들어갈 자리.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub folder: String,
    pub section: Option<String>,
}

impl Place {
    pub fn root() -> Self {
        Self { folder: ROOT.to_owned(), section: None }
    }
}

struct Item {
    id: String,
    section: Option<String>,
    kind: Kind,
    target: String,
    name: String,
    open: bool,
}

fn text(db: &Connection, sql: &str, id: &str) -> Result<Option<String>> {
    db.query_row(sql, [id], |r| r.get(0)).optional().map(Option::flatten)
}

/// `folder`의 Section. 놓인 순서대로.
fn sections(db: &Connection, folder: &str) -> Result<Vec<(String, String)>> {
    db.prepare_cached("SELECT id, name FROM section WHERE folder_id = ?1 ORDER BY position")?
        .query_map([folder], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

pub fn by_name(db: &Connection, folder: &str) -> Result<bool> {
    db.query_row("SELECT by_name FROM folder WHERE id = ?1", [folder], |r| r.get(0))
}

/// `folder`에 직접 든 항목. Section 밖의 것부터, 화면에 놓인 순서대로.
fn items(db: &Connection, folder: &str) -> Result<Vec<Item>> {
    let mut select = db.prepare_cached(
        "SELECT item.id, item.section_id, item.page_id, item.child_id,
                coalesce(page.name, folder.name), coalesce(folder.open, 0)
         FROM item
         LEFT JOIN page ON page.id = item.page_id
         LEFT JOIN folder ON folder.id = item.child_id
         LEFT JOIN section ON section.id = item.section_id
         WHERE item.folder_id = ?1 AND page.deleted_at IS NULL
         ORDER BY coalesce(section.position, -1), item.position",
    )?;
    let mut items: Vec<Item> = select
        .query_map([folder], |r| {
            let page: Option<String> = r.get(2)?;
            let child: Option<String> = r.get(3)?;
            Ok(Item {
                id: r.get(0)?,
                section: r.get(1)?,
                kind: if page.is_some() { Kind::Page } else { Kind::Folder },
                target: page.or(child).unwrap_or_default(),
                name: r.get(4)?,
                open: r.get(5)?,
            })
        })?
        .collect::<Result<_>>()?;
    if by_name(db, folder)? {
        for group in items.chunk_by_mut(|a, b| a.section == b.section) {
            group.sort_by_cached_key(|item| name_key(&item.name));
        }
    }
    Ok(items)
}

pub fn rows(db: &Connection) -> Result<Vec<Row>> {
    let mut out = Vec::new();
    push_rows(db, ROOT, 0, &mut out)?;
    Ok(out)
}

fn push_rows(db: &Connection, folder: &str, depth: usize, out: &mut Vec<Row>) -> Result<()> {
    let items = items(db, folder)?;
    let push = |section: Option<&str>, out: &mut Vec<Row>| -> Result<()> {
        for item in items.iter().filter(|item| item.section.as_deref() == section) {
            out.push(Row {
                key: item.id.clone(),
                kind: item.kind,
                id: item.target.clone(),
                name: item.name.clone(),
                depth,
                folder: folder.to_owned(),
                section: section.map(str::to_owned),
                open: item.open,
            });
            if item.open {
                push_rows(db, &item.target, depth + 1, out)?;
            }
        }
        Ok(())
    };
    push(None, out)?;
    for (id, name) in sections(db, folder)? {
        out.push(Row {
            key: id.clone(),
            kind: Kind::Section,
            id: id.clone(),
            name,
            depth,
            folder: folder.to_owned(),
            section: Some(id.clone()),
            open: true,
        });
        push(Some(&id), out)?;
    }
    Ok(())
}

/// 항목 하나를 `place`의 맨 아래에 넣는다.
fn insert(db: &Connection, place: &Place, page: Option<&str>, child: Option<&str>) -> Result<()> {
    db.execute(
        "INSERT INTO item (id, folder_id, section_id, position, page_id, child_id)
         VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM item WHERE folder_id = ?2), ?4, ?5)",
        params![new_id(), place.folder, place.section, page, child],
    )?;
    Ok(())
}

/// 어느 Folder에도 없는 Page는 루트에, 하나라도 있으면 루트 밖에 둔다.
pub fn settle(db: &Connection, page: &str) -> Result<()> {
    let homes: u32 = db.query_row(
        "SELECT count(*) FROM item WHERE page_id = ?1 AND folder_id <> ?2",
        [page, ROOT],
        |r| r.get(0),
    )?;
    let at_root: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM item WHERE page_id = ?1 AND folder_id = ?2)",
        [page, ROOT],
        |r| r.get(0),
    )?;
    match (homes, at_root) {
        (0, false) => insert(db, &Place::root(), Some(page), None),
        (1.., true) => {
            db.execute("DELETE FROM item WHERE page_id = ?1 AND folder_id = ?2", [page, ROOT]).map(|_| ())
        }
        _ => Ok(()),
    }
}

pub fn add_page(db: &Connection, page: &str, place: &Place) -> Result<()> {
    let there: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM item WHERE page_id = ?1 AND folder_id = ?2)",
        [page, &place.folder],
        |r| r.get(0),
    )?;
    if !there {
        insert(db, place, Some(page), None)?;
    }
    settle(db, page)
}

pub fn remove_page(db: &Connection, page: &str, folder: &str) -> Result<()> {
    db.execute("DELETE FROM item WHERE page_id = ?1 AND folder_id = ?2", [page, folder])?;
    settle(db, page)
}

/// 루트를 뺀 모든 Folder와 그 경로.
pub fn folders(db: &Connection) -> Result<Vec<(String, Vec<String>)>> {
    let mut out = Vec::new();
    push_folders(db, ROOT, &[], &mut out)?;
    Ok(out)
}

fn push_folders(
    db: &Connection,
    folder: &str,
    path: &[String],
    out: &mut Vec<(String, Vec<String>)>,
) -> Result<()> {
    for item in items(db, folder)?.into_iter().filter(|item| item.kind == Kind::Folder) {
        let path = [path, &[item.name]].concat();
        out.push((item.target.clone(), path.clone()));
        push_folders(db, &item.target, &path, out)?;
    }
    Ok(())
}

/// 루트에서부터 이름이 `path`인 Folder. 없는 것은 만든다.
pub fn folder_at(db: &Connection, path: &[String]) -> Outcome<String> {
    let mut at = ROOT.to_owned();
    for name in path {
        let found = items(db, &at)?.into_iter().find(|i| i.kind == Kind::Folder && i.name == *name);
        at = match found {
            Some(folder) => folder.target,
            None => create_folder(db, name, &Place { folder: at, section: None })?,
        };
    }
    Ok(at)
}

/// `page`가 든 Folder. 루트는 넣지 않는다.
pub fn folders_of(db: &Connection, page: &str) -> Result<Vec<String>> {
    db.prepare_cached("SELECT folder_id FROM item WHERE page_id = ?1 AND folder_id <> ?2")?
        .query_map([page, ROOT], |r| r.get(0))?
        .collect()
}

fn valid(name: &str) -> Outcome<&str> {
    match name.trim() {
        "" => Err(Error::Refused("이름을 써야 한다".to_owned())),
        name if name.contains(['\n', '\r']) => Err(Error::Refused("이름에 줄바꿈은 쓸 수 없다".to_owned())),
        name => Ok(name),
    }
}

pub fn create_folder(db: &Connection, name: &str, place: &Place) -> Outcome<String> {
    let (id, name) = (new_id(), valid(name)?);
    db.execute("INSERT INTO folder (id, name) VALUES (?1, ?2)", [&id, name])?;
    insert(db, place, None, Some(&id))?;
    open(db, &place.folder, true)?;
    Ok(id)
}

pub fn create_section(db: &Connection, name: &str, folder: &str) -> Outcome<String> {
    let (id, name) = (new_id(), valid(name)?);
    db.execute(
        "INSERT INTO section (id, folder_id, name, position)
         VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM section WHERE folder_id = ?2))",
        [&id, folder, name],
    )?;
    open(db, folder, true)?;
    Ok(id)
}

pub fn rename(db: &Connection, kind: Kind, id: &str, name: &str) -> Outcome<()> {
    let table = if kind == Kind::Folder { "folder" } else { "section" };
    db.execute(&format!("UPDATE {table} SET name = ?2 WHERE id = ?1"), [id, valid(name)?])?;
    Ok(())
}

/// Folder를 지운다. 안에 있던 Page는 이 Folder에서만 빠지고, Folder는 한 단계 위로 나온다.
pub fn delete_folder(db: &Connection, id: &str) -> Result<()> {
    let Some(parent) = text(db, "SELECT folder_id FROM item WHERE child_id = ?1", id)? else {
        return Ok(());
    };
    let inside = items(db, id)?;
    for item in inside.iter().filter(|item| item.kind == Kind::Folder) {
        db.execute("DELETE FROM item WHERE id = ?1", [&item.id])?;
        insert(db, &Place { folder: parent.clone(), section: None }, None, Some(&item.target))?;
    }
    db.execute("DELETE FROM folder WHERE id = ?1", [id])?;
    for item in inside.iter().filter(|item| item.kind == Kind::Page) {
        settle(db, &item.target)?;
    }
    Ok(())
}

/// Section을 지운다. 안에 있던 항목은 같은 Folder의 Section 밖 맨 아래로 나온다.
pub fn delete_section(db: &Connection, id: &str) -> Result<()> {
    let Some(folder) = text(db, "SELECT folder_id FROM section WHERE id = ?1", id)? else {
        return Ok(());
    };
    let mut items = items(db, &folder)?;
    // 차례를 바꾸지 않는 정렬이라 Section 밖 항목 다음에 온다.
    for item in items.iter_mut().filter(|item| item.section.as_deref() == Some(id)) {
        item.section = None;
    }
    items.sort_by_key(|item| item.section.is_some());
    place(db, &items)?;
    db.execute("DELETE FROM section WHERE id = ?1", [id])?;
    Ok(())
}

/// `items`를 놓인 순서와 Section대로 저장한다.
fn place(db: &Connection, items: &[Item]) -> Result<()> {
    let mut update = db.prepare_cached("UPDATE item SET position = ?2, section_id = ?3 WHERE id = ?1")?;
    for (position, item) in items.iter().enumerate() {
        update.execute(params![item.id, position as u32, item.section])?;
    }
    Ok(())
}

pub fn open(db: &Connection, folder: &str, open: bool) -> Result<()> {
    db.execute("UPDATE folder SET open = ?2 WHERE id = ?1", params![folder, open])?;
    Ok(())
}

pub fn sort_by_name(db: &Connection, folder: &str, on: bool) -> Result<()> {
    db.execute("UPDATE folder SET by_name = ?2 WHERE id = ?1", params![folder, on])?;
    Ok(())
}

/// Folder를 `parent` 안의 맨 아래로 옮긴다.
pub fn move_folder(db: &Connection, id: &str, parent: &str) -> Outcome<()> {
    let mut at = Some(parent.to_owned());
    while let Some(folder) = at {
        if folder == id {
            return Err(Error::Refused("자기 안으로 옮길 수 없다".to_owned()));
        }
        at = text(db, "SELECT folder_id FROM item WHERE child_id = ?1", &folder)?;
    }
    if text(db, "SELECT folder_id FROM item WHERE child_id = ?1", id)?.as_deref() != Some(parent) {
        db.execute("DELETE FROM item WHERE child_id = ?1", [id])?;
        insert(db, &Place { folder: parent.to_owned(), section: None }, None, Some(id))?;
        open(db, parent, true)?;
    }
    Ok(())
}

/// 사이드바의 줄 `key`를 한 칸 옮긴다. 항목은 Section의 끝을 넘으면 이웃한 Section으로 간다.
pub fn shift(db: &Connection, key: &str, down: bool) -> Outcome<()> {
    if let Some(folder) = text(db, "SELECT folder_id FROM section WHERE id = ?1", key)? {
        let mut ids: Vec<String> = sections(db, &folder)?.into_iter().map(|(id, _)| id).collect();
        let at = ids.iter().position(|id| id == key).unwrap_or(0);
        let to = if down { at + 1 } else { at.wrapping_sub(1) };
        if to < ids.len() {
            ids.swap(at, to);
            for (position, id) in ids.iter().enumerate() {
                db.execute("UPDATE section SET position = ?2 WHERE id = ?1", params![id, position as u32])?;
            }
        }
        return Ok(());
    }
    let Some(folder) = text(db, "SELECT folder_id FROM item WHERE id = ?1", key)? else {
        return Ok(());
    };
    let named = by_name(db, &folder)?;
    let mut items = items(db, &folder)?;
    let at = items.iter().position(|item| item.id == key).unwrap_or(0);
    let to = if down { at + 1 } else { at.wrapping_sub(1) };
    if items.get(to).is_some_and(|next| next.section == items[at].section) {
        if named {
            return Err(Error::Refused("이름순으로 정렬한 곳에서는 순서를 바꿀 수 없다".to_owned()));
        }
        items.swap(at, to);
    } else {
        let mut groups = vec![None];
        groups.extend(sections(db, &folder)?.into_iter().map(|(id, _)| Some(id)));
        let group = groups.iter().position(|g| *g == items[at].section).unwrap_or(0);
        let next = if down { group + 1 } else { group.wrapping_sub(1) };
        let Some(section) = groups.get(next) else { return Ok(()) };
        // 이웃한 Section의 가까운 쪽 끝으로 들어가므로 앞뒤 순서는 그대로다.
        items[at].section = section.clone();
    }
    if !named {
        place(db, &items)?;
    } else {
        db.execute("UPDATE item SET section_id = ?2 WHERE id = ?1", params![key, items[at].section])?;
    }
    Ok(())
}
