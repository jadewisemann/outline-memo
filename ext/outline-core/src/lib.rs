//! 앱의 Core. 화면(TSX)은 `outline-core`에서 [`Vault`]를 가져다 쓴다.

mod command;
mod document;
mod highlight;
mod outline;
mod settings;
mod syntax;
mod transfer;
mod tree;
mod vault;

use std::{collections::VecDeque, path::PathBuf};

use command::{Pick, RawNewline};
use nsh_core::prelude::*;
use outline::{Outline, Removed};

#[native_module("outline-core")]
fn native(registry: &mut Registry) {
    registry.class::<Vault>();
    registry.class::<Settings>();
}

/// 편집기에 띄울 Page.
#[derive(Debug, Clone, JsObject)]
pub struct OpenPage {
    /// 아직 만들지 않은 Page면 없다.
    pub id: Option<String>,
    pub name: String,
    pub text: String,
    /// 처음에 커서를 둘 자리.
    pub caret: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum RowKind {
    Page,
    Folder,
    Section,
}

/// 사이드바의 한 줄.
#[derive(Debug, Clone, JsObject)]
pub struct SidebarRow {
    /// 이 자리의 ID. 같은 Page도 Folder마다 다르다.
    pub key: String,
    pub kind: RowKind,
    /// Page, Folder, Section의 ID.
    pub id: String,
    pub name: String,
    pub depth: u32,
    /// 이 줄이 들어 있는 자리.
    pub place: Place,
    /// 펼친 Folder인지.
    pub open: bool,
}

/// 새 항목이 들어갈 자리.
#[derive(Debug, Clone, JsObject)]
pub struct Place {
    pub folder: String,
    pub section: Option<String>,
}

/// 문단으로 이은 Page.
#[derive(Debug, Clone, JsObject)]
pub struct Document {
    pub text: String,
    pub spans: Vec<Span>,
    pub caret: Position,
}

/// 다른 Block을 가리키는 자리.
#[derive(Debug, Clone, JsObject)]
pub struct BlockRef {
    pub line: u32,
    /// 가리키는 Block의 ID.
    pub block: String,
    /// 가리키는 Block의 글. 없는 Block이면 없다.
    pub text: Option<String>,
}

/// 찾은 Block과 그 Page.
#[derive(Debug, Clone, JsObject)]
pub struct Found {
    pub page: String,
    pub page_name: String,
    pub block: String,
    pub text: String,
}

#[derive(Debug, Clone, JsObject)]
pub struct PageName {
    pub id: String,
    pub name: String,
}

/// 휴지통에 있는 Page.
#[derive(Debug, Clone, JsObject)]
pub struct TrashedPage {
    pub id: String,
    pub name: String,
    /// 영구 삭제될 시각(밀리초).
    pub expires_at: f64,
}

#[derive(Debug, Clone, JsObject)]
pub struct FolderPath {
    pub id: String,
    /// 루트에서부터의 Folder 이름.
    pub path: Vec<String>,
}

/// Block 구조를 바꾸는 명령.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum BlockCommand {
    NewBlock,
    LineBreak,
    Indent,
    Outdent,
    MoveUp,
    MoveDown,
    Delete,
    Join,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, Copy, JsObject)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

#[derive(Debug, Clone, JsObject)]
pub struct TextEdit {
    pub range: Range,
    pub text: String,
}

/// 편집기에 적용할 변경. Vault에는 이미 저장되어 있다.
#[derive(Debug, Clone, JsObject)]
pub struct Change {
    /// 한 번에 적용할 수정.
    pub edits: Vec<TextEdit>,
    /// 적용한 뒤의 선택.
    pub selections: Vec<Selection>,
    /// 적용하기 전에 편집기의 마지막 편집을 실행 취소해야 하는지.
    pub undo: bool,
}

/// `start_line`은 보이고 그 아래로 `end_line`까지 접히는 줄들.
#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
pub struct FoldRange {
    pub start_line: u32,
    pub end_line: u32,
}

/// 편집기의 접기.
#[derive(Debug, Clone, JsObject)]
pub struct Folding {
    /// 접을 수 있는 줄. 마지막으로 돌려준 뒤 그대로면 `null`.
    pub ranges: Option<Vec<FoldRange>>,
    /// 접혀 있는 줄.
    pub folded: Vec<FoldRange>,
}

/// 서식을 맡은 Plugin마다 하나씩 켜는 문법.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum Syntax {
    Markdown,
    PageLink,
    Task,
    CodeBlock,
    Link,
    BlockRef,
}

/// 서식의 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum SpanKind {
    Marker,
    Heading,
    Bold,
    Italic,
    Strike,
    Code,
    PageLink,
    Link,
    BlockRef,
    Checkbox,
    Done,
    CodeBlock,
    TokenComment,
    TokenString,
    TokenConstant,
    TokenKeyword,
    TokenFunction,
    TokenType,
}

/// 서식이 있는 자리. 서로 겹치지 않는다.
#[derive(Debug, Clone, JsObject)]
pub struct Span {
    /// 이 자리에 걸린 서식. 바깥 것부터.
    pub kinds: Vec<SpanKind>,
    /// 헤딩의 단계(1부터). 헤딩이 아니면 0.
    pub level: u32,
    pub range: Range,
}

#[derive(Debug, Clone, Copy, JsObject)]
pub struct Lines {
    pub first: u32,
    pub last: u32,
}

/// Block Selection으로 고른 것. 아무것도 고르지 않았으면 비어 있다.
#[derive(Debug, Clone, JsObject)]
pub struct Picked {
    pub lines: Vec<Lines>,
    /// 고른 Block의 수.
    pub blocks: u32,
}

/// 편집기에 띄운 Page.
struct Open {
    /// 없는 Page로 가는 링크를 따라왔으면 내용이 생길 때까지 없다.
    id: Option<String>,
    name: String,
    outline: Outline,
}

/// 열려 있는 Vault. 한 번에 Page 하나를 편집한다.
#[class]
pub struct Vault {
    vault: vault::Vault,
    page: Option<Open>,
    text: String,
    /// 편집기에 적용하라고 돌려준 변경의 결과 가운데 아직 편집기가 알려 오지 않은 것.
    /// 마지막은 `text`와 같다.
    expected: VecDeque<String>,
    /// 마지막으로 돌려준, 접을 수 있는 줄.
    ranges: Vec<FoldRange>,
    removed: Removed,
    /// Block Selection으로 고른 Block들.
    picks: Vec<Pick>,
}

#[class]
impl Vault {
    /// `path`의 Vault를 연다. 없으면 만든다.
    pub fn new(path: String) -> Result<Self, String> {
        let vault = vault::Vault::open(&PathBuf::from(path)).map_err(message)?;
        Ok(Vault {
            vault,
            page: None,
            text: String::new(),
            expected: VecDeque::new(),
            ranges: Vec::new(),
            removed: Removed::default(),
            picks: Vec::new(),
        })
    }

    /// 처음 실행할 때 쓰는 Vault 파일의 경로.
    pub fn default_path() -> Result<String, String> {
        Ok(format!("{}/personal.db", app_dir()?))
    }

    /// Page를 연다. `id`가 없거나 그 Page가 없으면 첫 Page를 열고, 하나도 없으면 만든다.
    pub fn open_page(&mut self, id: Option<String>) -> Result<OpenPage, String> {
        let found = match id {
            Some(id) => self.vault.page(&id).map_err(message)?,
            None => None,
        };
        let page = match found {
            Some(page) => page,
            None => match self.vault.first_page().map_err(message)? {
                Some(page) => page,
                None => self.vault.create_page("시작", &tree::Place::root()).map_err(message)?,
            },
        };
        let outline = self.vault.load(&page.id).map_err(message)?;
        Ok(self.show(Open { id: Some(page.id), name: page.name, outline }))
    }

    /// `name`이라는 Page를 연다. 없으면 빈 Page를 띄우고, 내용이 처음 생길 때 만든다.
    pub fn open_named(&mut self, name: String) -> Result<OpenPage, String> {
        match self.vault.page_named(&name).map_err(message)? {
            Some(page) => self.open_page(Some(page.id)),
            None => Ok(self.show(Open { id: None, name: name.trim().to_owned(), outline: Outline::default() })),
        }
    }

    /// Page를 열고 `block`에 커서를 둔다. 접힌 곳에 있으면 펼친다.
    pub fn open_block(&mut self, page: String, block: String) -> Result<OpenPage, String> {
        let mut open = self.open_page(Some(page))?;
        let outline = self.outline()?;
        if let Some(line) = outline.line_of(&block) {
            outline.reveal(line);
            self.write()?;
            open.caret = command::text_start(&self.text, line).into();
        }
        Ok(open)
    }

    /// Vault 파일이 있는지.
    pub fn exists(path: String) -> bool {
        PathBuf::from(path).is_file()
    }

    /// 모든 Page. 이름 순서로.
    pub fn pages(&self) -> Result<Vec<PageName>, String> {
        let pages = self.vault.pages().map_err(message)?;
        Ok(pages.into_iter().map(|p| PageName { id: p.id, name: p.name }).collect())
    }

    /// 띄어 쓴 말이 모두 든 Block. 글은 찾은 말이 있는 줄만 돌려준다.
    pub fn search(&self, query: String) -> Result<Vec<Found>, String> {
        let word = query.split_whitespace().next().unwrap_or_default().to_lowercase();
        let line = |text: &str| {
            let found = text.lines().find(|line| line.to_lowercase().contains(&word));
            found.or_else(|| text.lines().next()).unwrap_or_default().to_owned()
        };
        let found = self.vault.search(&query).map_err(message)?;
        Ok(found.into_iter().map(|f| Found { text: line(&f.text), ..f.into() }).collect())
    }

    /// 지금 Page를 가리키는 Block.
    pub fn backlinks(&self) -> Result<Vec<Found>, String> {
        let found = self.vault.backlinks(&self.page_name()).map_err(message)?;
        Ok(found.into_iter().map(Into::into).collect())
    }

    /// Page를 휴지통으로 옮긴다. `now`는 지금 시각(밀리초)이다.
    pub fn trash(&self, page: String, now: f64) -> Result<(), String> {
        self.vault.trash(&page, now as i64).map_err(message)
    }

    /// 휴지통의 Page. 나중에 지운 것부터.
    pub fn trashed(&self) -> Result<Vec<TrashedPage>, String> {
        let trashed = self.vault.trashed().map_err(message)?;
        Ok(trashed
            .into_iter()
            .map(|t| TrashedPage { id: t.page.id, name: t.page.name, expires_at: (t.deleted_at + vault::TRASH_MS) as f64 })
            .collect())
    }

    /// 휴지통에서 되살린다.
    pub fn restore(&mut self, page: String) -> Result<(), String> {
        self.vault.restore(&page).map_err(message)
    }

    /// 휴지통에 둔 지 30일이 지난 Page를 영구 삭제한다.
    pub fn purge(&mut self, now: f64) -> Result<(), String> {
        self.vault.purge(now as i64).map_err(message)
    }

    /// 지금 열린 Page의 텍스트.
    pub fn text(&self) -> String {
        self.text.clone()
    }

    /// 지금 열린 Page의 ID. 아직 만들지 않았으면 `null`.
    pub fn page_id(&self) -> Option<String> {
        self.page.as_ref()?.id.clone()
    }

    /// 지금 열린 Page의 이름.
    pub fn page_name(&self) -> String {
        self.page.as_ref().map(|page| page.name.clone()).unwrap_or_default()
    }

    /// 이 자리가 든 Block의 ID.
    pub fn block_id(&self, position: Position) -> String {
        let id = self.page.as_ref().and_then(|page| page.outline.id_at(position.line as usize));
        id.unwrap_or_default().to_owned()
    }

    /// 화면에 보이는 줄의 Block 참조와 가리키는 Block의 글.
    pub fn block_refs(&self, shown: Lines) -> Result<Vec<BlockRef>, String> {
        let refs = syntax::block_refs(&self.text, shown.first as usize..shown.last as usize + 1);
        refs.into_iter()
            .map(|(line, block)| {
                let text = self.vault.block(&block).map_err(message)?.map(|found| found.text);
                Ok(BlockRef { line: line as u32, block, text })
            })
            .collect()
    }

    /// 커서가 닿은 Block 참조가 가리키는 Block.
    pub fn block_ref_at(&self, position: Position) -> Result<Option<Found>, String> {
        let Some(id) = syntax::block_ref_at(&self.text, position.into()) else { return Ok(None) };
        Ok(self.vault.block(&id).map_err(message)?.map(Into::into))
    }

    /// 커서가 닿은 일반 링크의 주소.
    pub fn link_at(&self, position: Position) -> Option<String> {
        syntax::link_at(&self.text, position.into())
    }

    /// 커서가 닿은 Page Link가 가리키는 이름.
    pub fn page_link_at(&self, position: Position) -> Option<String> {
        syntax::page_link_at(&self.text, position.into())
    }

    /// 사이드바에 보이는 줄.
    pub fn rows(&mut self) -> Result<Vec<SidebarRow>, String> {
        Ok(self.tree(tree::rows)?.into_iter().map(Into::into).collect())
    }

    /// 루트를 뺀 모든 Folder.
    pub fn folders(&mut self) -> Result<Vec<FolderPath>, String> {
        let folders = self.tree(tree::folders)?;
        Ok(folders.into_iter().map(|(id, path)| FolderPath { id, path }).collect())
    }

    /// Page가 든 Folder들의 ID.
    pub fn folders_of(&mut self, page: String) -> Result<Vec<String>, String> {
        self.tree(|db| tree::folders_of(db, &page))
    }

    /// Page를 Folder에 넣거나 뺀다. 어느 Folder에도 없으면 루트에 보인다.
    pub fn set_in_folder(&mut self, page: String, folder: String, on: bool) -> Result<(), String> {
        self.tree(|db| match on {
            true => tree::add_page(db, &page, &tree::Place { folder, section: None }),
            false => tree::remove_page(db, &page, &folder),
        })
    }

    /// `name`이라는 Page가 없으면, 루트에서부터 이름이 `folders`인 Folder 안에 만든다.
    pub fn create_page_in(&mut self, name: String, folders: Vec<String>) -> Result<(), String> {
        if self.vault.page_named(&name).map_err(message)?.is_some() {
            return Ok(());
        }
        let folder = self.tree(|db| tree::folder_at(db, &folders))?;
        self.vault.create_page(&name, &tree::Place { folder, section: None }).map_err(message)?;
        Ok(())
    }

    /// Folder를 만들고 그 ID를 돌려준다.
    pub fn create_folder(&mut self, name: String, place: Place) -> Result<String, String> {
        self.tree(|db| tree::create_folder(db, &name, &place.into()))
    }

    /// Folder 안에 Section을 만들고 그 ID를 돌려준다.
    pub fn create_section(&mut self, name: String, folder: String) -> Result<String, String> {
        self.tree(|db| tree::create_section(db, &name, &folder))
    }

    /// Folder를 다른 Folder 안으로 옮긴다.
    pub fn move_folder(&mut self, id: String, parent: String) -> Result<(), String> {
        self.tree(|db| tree::move_folder(db, &id, &parent))
    }

    /// Folder나 Section을 지운다. 안에 있던 것은 지우지 않고 밖으로 꺼낸다.
    pub fn delete_group(&mut self, kind: RowKind, id: String) -> Result<(), String> {
        self.tree(|db| match kind {
            RowKind::Folder => tree::delete_folder(db, &id),
            RowKind::Section => tree::delete_section(db, &id),
            RowKind::Page => Ok(()),
        })
    }

    /// 사이드바의 줄을 한 칸 옮긴다.
    pub fn shift(&mut self, key: String, down: bool) -> Result<(), String> {
        self.tree(|db| tree::shift(db, &key, down))
    }

    /// Folder를 펼치거나 접는다.
    pub fn set_open(&mut self, folder: String, open: bool) -> Result<(), String> {
        self.tree(|db| tree::open(db, &folder, open))
    }

    /// Folder를 이름순으로 정렬하는지.
    pub fn sorted_by_name(&mut self, folder: String) -> Result<bool, String> {
        self.tree(|db| tree::by_name(db, &folder))
    }

    /// Folder를 이름순으로 정렬하거나, 직접 정한 순서로 되돌린다.
    pub fn sort_by_name(&mut self, folder: String, on: bool) -> Result<(), String> {
        self.tree(|db| tree::sort_by_name(db, &folder, on))
    }

    /// `name`이라는 Page를 `place`에 만들고 그 ID를 돌려준다. 이미 있으면 그 Page의 ID다.
    pub fn create_page(&mut self, name: String, place: Option<Place>) -> Result<String, String> {
        let place = place.map_or_else(tree::Place::root, Into::into);
        Ok(self.vault.create_page(&name, &place).map_err(message)?.id)
    }

    /// 이름을 바꾼다. 다른 Page가 쓰는 이름이면 바꾸지 않고 이유를 알린다. 지금 열린 Page의
    /// Page Link도 바뀌어서 다시 열어야 하면 `true`.
    pub fn rename(&mut self, kind: RowKind, id: String, name: String) -> Result<bool, String> {
        if kind != RowKind::Page {
            self.tree(|db| tree::rename(db, kind.into(), &id, &name))?;
            return Ok(false);
        }
        self.vault.rename_page(&id, &name).map_err(message)?;
        let Some(page) = &mut self.page else { return Ok(false) };
        let Some(open) = &page.id else { return Ok(false) };
        page.name = self.vault.page(open).map_err(message)?.map(|p| p.name).unwrap_or_default();
        Ok(self.vault.load(open).map_err(message)?.to_text() != self.text)
    }

    /// `selections`에서 `command`를 실행하고 저장한다. 할 일이 없으면 `null`.
    pub fn run(
        &mut self,
        command: BlockCommand,
        selections: Vec<Selection>,
    ) -> Result<Option<Change>, String> {
        let folded = self.folded()?;
        let selections = self.positions(&selections);
        let change = match (command, self.picks.last()) {
            // 고른 Block을 지우지 않고 그 아래에 새 Block을 만든다.
            (BlockCommand::NewBlock | BlockCommand::LineBreak, Some(_)) => {
                let end = command::picked(&self.text, &self.picks).last().map(|s| s.anchor.max(s.head));
                let end = end.unwrap_or(selections[0].head);
                command::run(command.into(), &self.text, &[command::Selection { anchor: end, head: end }], &folded)
            }
            _ => command::run(command.into(), &self.text, &selections, &folded),
        };
        match change {
            Some(change) => self.apply(change).map(Some),
            None => Ok(None),
        }
    }

    /// 편집기의 새 선택을 받아들인다. Block 경계를 넘었으면 Block Selection으로 바꾼
    /// 선택을 돌려준다.
    pub fn select(&mut self, selections: Vec<Selection>) -> Option<Vec<Selection>> {
        if !self.picks.is_empty() && self.picked_selections() == selections {
            return None;
        }
        self.picks = command::pick(&self.text, &self.positions(&selections)).unwrap_or_default();
        let picked = self.picked_selections();
        (!self.picks.is_empty() && picked != selections).then_some(picked)
    }

    /// Block Selection을 한 Block씩 늘리거나 줄인다. Block Selection이 아니면 `null`.
    pub fn extend(&mut self, down: bool) -> Result<Option<Vec<Selection>>, String> {
        if self.picks.is_empty() {
            return Ok(None);
        }
        let folded = self.folded()?;
        self.picks = command::extend(&self.text, &self.picks, down, &folded);
        Ok(Some(self.picked_selections()))
    }

    /// 커서 하나가 Block이나 줄의 맨 앞에 있는지.
    pub fn at_start(&self, selections: Vec<Selection>) -> bool {
        command::at_start(&self.text, &self.positions(&selections))
    }

    /// Block Selection으로 고른 것.
    pub fn picked(&self) -> Picked {
        let lines = command::picked_lines(&self.text, &self.picks);
        Picked {
            lines: lines.into_iter().map(|(first, last)| Lines { first: first as u32, last: last as u32 }).collect(),
            blocks: command::picked_count(&self.text, &self.picks) as u32,
        }
    }

    /// Block Selection으로 고른 Block의 텍스트.
    pub fn copy(&self) -> String {
        command::copy(&self.text, &command::picked(&self.text, &self.picks))
    }

    /// `pasted`를 붙인다. 편집기에 맡길 글이면 `null`.
    pub fn paste(&mut self, pasted: String, selections: Vec<Selection>) -> Result<Option<Change>, String> {
        match command::paste(&self.text, &self.positions(&selections), &pasted, !self.picks.is_empty()) {
            Some(change) => self.apply(change).map(Some),
            None => Ok(None),
        }
    }

    /// 실행 취소나 다시 실행을 한 편집기에서 직접 읽은 텍스트를 저장한다. 편집기의 알림은
    /// 이보다 먼저 올 수도, 나중에 올 수도 있다.
    pub fn sync(&mut self, text: String) -> Result<(), String> {
        if text != self.text {
            self.save(&text, None)?;
            self.expected.push_back(text);
        }
        Ok(())
    }

    /// `selection`이 있는 Block의 자식을 접거나 펼친다. 바뀌었으면 `true`.
    pub fn fold(&mut self, selection: Selection, folded: bool) -> Result<bool, String> {
        let line = self.positions(&[selection])[0].head.line;
        let changed = self.outline()?.fold(line, folded);
        if changed {
            self.write()?;
        }
        Ok(changed)
    }

    /// 편집기에 적용할 접기. 편집기는 고친 줄의 접기를 스스로 풀기 때문에, 텍스트가
    /// 바뀔 때마다 다시 적용해야 한다.
    pub fn folding(&mut self) -> Result<Folding, String> {
        let folds = self.outline()?.folds();
        let range = |f: &outline::Fold| FoldRange { start_line: f.start as u32, end_line: f.end as u32 };
        let ranges: Vec<FoldRange> = folds.iter().map(range).collect();
        let changed = ranges != self.ranges;
        if changed {
            self.ranges.clone_from(&ranges);
        }
        Ok(Folding {
            ranges: changed.then_some(ranges),
            folded: folds.iter().filter(|f| f.folded).map(range).collect(),
        })
    }

    /// 편집기에서 바뀐 접기를 저장한다. `text`가 저장한 것과 다르면 아직 알려 오지 않은
    /// 편집 때문에 풀린 것이므로 무시한다.
    pub fn refolded(&mut self, text: String, folded: Vec<FoldRange>) -> Result<(), String> {
        if text != self.text {
            return Ok(());
        }
        let starts: Vec<usize> = folded.iter().map(|f| f.start_line as usize).collect();
        self.outline()?.set_folded(&starts);
        self.write()
    }

    /// 지금 텍스트에서 `syntaxes`의 서식이 있는 자리. `shown` 밖에서는 줄 높이를 바꾸는
    /// 것만 찾는다.
    pub fn spans(&self, syntaxes: Vec<Syntax>, shown: Lines) -> Vec<Span> {
        let on: Vec<syntax::Syntax> = syntaxes.into_iter().map(Into::into).collect();
        syntax::pieces(&self.text, &on, shown.first as usize..shown.last as usize + 1).into_iter().map(Into::into).collect()
    }

    /// 지금 Page를 글머리 기호와 들여쓰기 없이 문단으로 이은 글. `caret`은 편집기의 자리다.
    pub fn document(&self, syntaxes: Vec<Syntax>, caret: Position) -> Document {
        let document = document::Document::new(&self.text);
        let on: Vec<syntax::Syntax> = syntaxes.into_iter().map(Into::into).collect();
        let spans = syntax::pieces(&self.text, &on, 0..usize::MAX)
            .into_iter()
            .map(|(start, end, kinds)| (document.place(start), document.place(end), kinds))
            .filter(|(start, end, _)| start < end)
            .map(Into::into)
            .collect();
        Document { spans, caret: document.place(caret.into()).into(), text: document.text }
    }

    /// 모든 Page를 빈 폴더에 `.md` 파일로 내보내고 그 수를 돌려준다.
    pub fn export_to(&mut self, folder: String) -> Result<u32, String> {
        transfer::export(&mut self.vault, &folder).map(|n| n as u32).map_err(message)
    }

    /// 폴더의 `.md` 파일을 Page로 가져오고 그 수를 돌려준다.
    pub fn import_from(&mut self, folder: String) -> Result<u32, String> {
        transfer::import(&mut self.vault, &folder).map(|n| n as u32).map_err(message)
    }

    /// Plugin이 `target`(Page의 ID)에 적어 둔 값.
    pub fn data(&self, plugin: String, target: String, key: String) -> Result<Option<String>, String> {
        self.vault.data(&plugin, &target, &key).map_err(message)
    }

    /// Plugin의 값을 적는다. `null`이면 지운다.
    pub fn set_data(&self, plugin: String, target: String, key: String, value: Option<String>) -> Result<(), String> {
        self.vault.set_data(&plugin, &target, &key, value.as_deref()).map_err(message)
    }

    /// 선택한 글자를 `mark`로 감싸거나 푼다.
    pub fn wrap(&mut self, mark: String, selections: Vec<Selection>) -> Result<Change, String> {
        self.apply(command::wrap(&self.text, &self.positions(&selections), &mark))
    }

    /// 고른 Block을 할 일로 만들거나 완료 상태를 바꾼다.
    pub fn toggle_task(&mut self, selections: Vec<Selection>) -> Result<Change, String> {
        self.apply(command::toggle_task(&self.text, &self.positions(&selections)))
    }

    /// 편집기가 알려 온 새 텍스트를 저장한다.
    ///
    /// 편집기가 스스로 줄을 바꿨으면 그 줄을 새 Block으로 만드는 변경을 돌려준다.
    /// `history`는 실행 취소나 다시 실행으로 바뀐 텍스트라는 뜻이고,
    /// 이때는 줄바꿈을 찾지 않는다.
    pub fn edit(&mut self, text: String, history: Option<bool>) -> Result<Option<Change>, String> {
        if let Some(n) = self.expected.iter().position(|t| *t == text) {
            self.expected.drain(..=n);
            return Ok(None);
        }
        self.expected.clear();
        let newline = match history {
            Some(true) => None,
            _ => command::raw_newline(&self.text, &text),
        };
        match newline {
            // 줄바꿈은 따로 실행 취소되므로, 되돌리고 새 Block 만들기 한 번으로 바꾼다.
            Some(RawNewline::Lone { at }) => {
                self.expected.push_back(self.text.clone());
                let change = self.run(BlockCommand::NewBlock, vec![caret(at)])?;
                Ok(change.map(|c| Change { undo: true, ..c }))
            }
            // 되돌리면 함께 들어온 글자까지 사라지므로, 새로 생긴 줄만 Block으로 바꾼다.
            Some(RawNewline::WithText { line }) => {
                self.save(&text, None)?;
                self.run(BlockCommand::NewBlock, vec![caret(command::Position { line, column: 0 })])
            }
            None => {
                self.save(&text, None)?;
                Ok(None)
            }
        }
    }
}

impl Vault {
    fn show(&mut self, mut page: Open) -> OpenPage {
        if page.outline.blocks().is_empty() {
            page.outline.update("", &mut self.removed);
        }
        self.text = page.outline.to_text();
        self.expected.clear();
        self.ranges.clear();
        self.picks.clear();
        let open = OpenPage { id: page.id.clone(), name: page.name.clone(), text: self.text.clone(), caret: command::text_start(&self.text, 0).into() };
        self.page = Some(page);
        open
    }

    fn tree<T, E: From<rusqlite::Error> + std::fmt::Display>(
        &mut self,
        action: impl FnOnce(&rusqlite::Connection) -> Result<T, E>,
    ) -> Result<T, String> {
        self.vault.tree(action).map_err(message)
    }

    fn apply(&mut self, change: command::Change) -> Result<Change, String> {
        let text = command::apply(&self.text, &change.edits);
        let moved = |old: usize| change.order.as_ref()?.iter().position(|o| *o == Some(old));
        let follow = |p: &Pick| Some(Pick { anchor: moved(p.anchor)?, head: moved(p.head)? });
        self.picks = self.picks.iter().filter_map(follow).collect();
        self.save(&text, change.order.as_deref())?;
        let selections = if self.picks.is_empty() {
            change.selections.iter().map(|s| (*s).into()).collect()
        } else {
            self.picked_selections()
        };
        // 접힌 Block의 자식이 된 자리에 커서가 있으면 펼친다.
        for selection in &selections {
            self.outline()?.reveal(selection.head.line as usize);
        }
        self.write()?;
        self.expected.push_back(text);
        Ok(Change { edits: change.edits.into_iter().map(Into::into).collect(), selections, undo: false })
    }

    fn positions(&self, selections: &[Selection]) -> Vec<command::Selection> {
        let selections: Vec<command::Selection> = selections.iter().map(|s| (*s).into()).collect();
        command::clamp(&self.text, &selections)
    }

    fn picked_selections(&self) -> Vec<Selection> {
        command::picked(&self.text, &self.picks).into_iter().map(Into::into).collect()
    }

    /// 자식을 접어 둔 Block의 번호.
    fn folded(&mut self) -> Result<Vec<usize>, String> {
        let blocks = self.outline()?.blocks().iter().enumerate();
        Ok(blocks.filter(|(_, b)| b.folded).map(|(n, _)| n).collect())
    }

    fn save(&mut self, text: &str, order: Option<&[Option<usize>]>) -> Result<(), String> {
        let Some(Open { outline, .. }) = &mut self.page else {
            return Err("열린 Page가 없다".to_owned());
        };
        match order {
            Some(order) => outline.rearrange(text, order, &mut self.removed),
            None => {
                self.picks.clear();
                outline.update(text, &mut self.removed);
            }
        }
        self.write()?;
        self.text = text.to_owned();
        Ok(())
    }

    fn outline(&mut self) -> Result<&mut Outline, String> {
        self.page.as_mut().map(|page| &mut page.outline).ok_or_else(|| "열린 Page가 없다".to_owned())
    }

    fn write(&mut self) -> Result<(), String> {
        let page = self.page.as_mut().ok_or("열린 Page가 없다")?;
        let id = match &page.id {
            Some(id) => id,
            None if page.outline.blocks().iter().all(|b| b.text.is_empty()) => return Ok(()),
            None => {
                // 띄워 둔 사이에 같은 이름의 Page가 생겼으면, 그 내용을 덮어쓰지 않게 따로 만든다.
                page.name = self.vault.free_name(&page.name).map_err(message)?;
                let created = self.vault.create_page(&page.name, &tree::Place::root()).map_err(message)?;
                page.id.insert(created.id)
            }
        };
        self.vault.save(id, &page.outline).map_err(message)
    }
}

/// Vault와 분리된 설정 파일 하나.
#[class]
pub struct Settings {
    settings: settings::Settings,
}

#[class]
impl Settings {
    /// `path`의 설정을 연다. 파일이 없으면 빈 설정이다.
    pub fn new(path: String) -> Self {
        Settings { settings: settings::Settings::open(PathBuf::from(path)) }
    }

    /// 처음 실행할 때 쓰는 설정 파일의 경로.
    pub fn default_path() -> Result<String, String> {
        Ok(format!("{}/settings.toml", app_dir()?))
    }

    /// 파일이 바뀌었으면 다시 읽고 `true`.
    pub fn reload(&mut self) -> bool {
        self.settings.reload()
    }

    /// 설정 파일을 읽을 수 없는 이유. 읽을 수 있으면 `null`.
    pub fn error(&self) -> Option<String> {
        self.settings.error().map(str::to_owned)
    }

    /// 설정 전체(JSON).
    pub fn json(&self) -> String {
        self.settings.json()
    }

    /// `keys`가 가리키는 값을 `value`(JSON)로 바꾸고 저장한다. `value`가 없으면 지운다.
    pub fn set(&mut self, keys: Vec<String>, value: Option<String>) -> Result<(), String> {
        self.settings.set(&keys, value.as_deref())
    }
}

fn app_dir() -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|e| e.to_string())?;
    Ok(format!("{home}/Library/Application Support/outline-memo"))
}

fn caret(at: command::Position) -> Selection {
    Selection { anchor: at.into(), head: at.into() }
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl From<BlockCommand> for command::Command {
    fn from(c: BlockCommand) -> Self {
        match c {
            BlockCommand::NewBlock => Self::NewBlock,
            BlockCommand::LineBreak => Self::LineBreak,
            BlockCommand::Indent => Self::Indent,
            BlockCommand::Outdent => Self::Outdent,
            BlockCommand::MoveUp => Self::MoveUp,
            BlockCommand::MoveDown => Self::MoveDown,
            BlockCommand::Delete => Self::Delete,
            BlockCommand::Join => Self::Join,
        }
    }
}

impl From<vault::Found> for Found {
    fn from(f: vault::Found) -> Self {
        Self { page: f.page.id, page_name: f.page.name, block: f.block, text: f.text }
    }
}

impl From<tree::Kind> for RowKind {
    fn from(kind: tree::Kind) -> Self {
        match kind {
            tree::Kind::Page => Self::Page,
            tree::Kind::Folder => Self::Folder,
            tree::Kind::Section => Self::Section,
        }
    }
}

impl From<RowKind> for tree::Kind {
    fn from(kind: RowKind) -> Self {
        match kind {
            RowKind::Page => Self::Page,
            RowKind::Folder => Self::Folder,
            RowKind::Section => Self::Section,
        }
    }
}

impl From<Place> for tree::Place {
    fn from(place: Place) -> Self {
        Self { folder: place.folder, section: place.section }
    }
}

impl From<tree::Row> for SidebarRow {
    fn from(row: tree::Row) -> Self {
        Self {
            key: row.key,
            kind: row.kind.into(),
            id: row.id,
            name: row.name,
            depth: row.depth as u32,
            place: Place { folder: row.folder, section: row.section },
            open: row.open,
        }
    }
}

impl From<Syntax> for syntax::Syntax {
    fn from(s: Syntax) -> Self {
        match s {
            Syntax::Markdown => Self::Markdown,
            Syntax::PageLink => Self::PageLink,
            Syntax::Task => Self::Task,
            Syntax::CodeBlock => Self::CodeBlock,
            Syntax::Link => Self::Link,
            Syntax::BlockRef => Self::BlockRef,
        }
    }
}

impl From<syntax::Kind> for SpanKind {
    fn from(k: syntax::Kind) -> Self {
        match k {
            syntax::Kind::Marker => Self::Marker,
            syntax::Kind::Heading(_) => Self::Heading,
            syntax::Kind::Bold => Self::Bold,
            syntax::Kind::Italic => Self::Italic,
            syntax::Kind::Strike => Self::Strike,
            syntax::Kind::Code => Self::Code,
            syntax::Kind::PageLink => Self::PageLink,
            syntax::Kind::Link => Self::Link,
            syntax::Kind::BlockRef => Self::BlockRef,
            syntax::Kind::Checkbox => Self::Checkbox,
            syntax::Kind::Done => Self::Done,
            syntax::Kind::CodeBlock => Self::CodeBlock,
            syntax::Kind::Token(highlight::Token::Comment) => Self::TokenComment,
            syntax::Kind::Token(highlight::Token::String) => Self::TokenString,
            syntax::Kind::Token(highlight::Token::Constant) => Self::TokenConstant,
            syntax::Kind::Token(highlight::Token::Keyword) => Self::TokenKeyword,
            syntax::Kind::Token(highlight::Token::Function) => Self::TokenFunction,
            syntax::Kind::Token(highlight::Token::Type) => Self::TokenType,
        }
    }
}

impl From<(command::Position, command::Position, Vec<syntax::Kind>)> for Span {
    fn from((start, end, kinds): (command::Position, command::Position, Vec<syntax::Kind>)) -> Self {
        let level = kinds.iter().find_map(|k| match k {
            syntax::Kind::Heading(level) => Some(u32::from(*level)),
            _ => None,
        });
        Self {
            kinds: kinds.into_iter().map(Into::into).collect(),
            level: level.unwrap_or(0),
            range: Range { start: start.into(), end: end.into() },
        }
    }
}

impl From<Position> for command::Position {
    fn from(p: Position) -> Self {
        Self { line: p.line as usize, column: p.column as usize }
    }
}

impl From<command::Position> for Position {
    fn from(p: command::Position) -> Self {
        Self { line: p.line as u32, column: p.column as u32 }
    }
}

impl From<Selection> for command::Selection {
    fn from(s: Selection) -> Self {
        Self { anchor: s.anchor.into(), head: s.head.into() }
    }
}

impl From<command::Selection> for Selection {
    fn from(s: command::Selection) -> Self {
        Self { anchor: s.anchor.into(), head: s.head.into() }
    }
}

impl From<command::Edit> for TextEdit {
    fn from(e: command::Edit) -> Self {
        Self { range: Range { start: e.start.into(), end: e.end.into() }, text: e.text }
    }
}
