//! 앱의 Core. 화면(TSX)은 `outline-core`에서 [`Vault`]를 가져다 쓴다.

mod command;
mod outline;
mod settings;
mod syntax;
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
    pub id: String,
    pub name: String,
    pub text: String,
}

/// 사이드바의 한 줄.
#[derive(Debug, Clone, JsObject)]
pub struct SidebarRow {
    pub id: String,
    pub name: String,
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

/// 열려 있는 Vault. 한 번에 Page 하나를 편집한다.
#[class]
pub struct Vault {
    vault: vault::Vault,
    page: Option<(String, Outline)>,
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
                None => self.vault.create_page("시작").map_err(message)?,
            },
        };
        let mut outline = self.vault.load(&page.id).map_err(message)?;
        if outline.blocks().is_empty() {
            outline.update("", &mut self.removed);
        }
        self.text = outline.to_text();
        self.expected.clear();
        self.ranges.clear();
        self.picks.clear();
        self.page = Some((page.id.clone(), outline));
        Ok(OpenPage { id: page.id, name: page.name, text: self.text.clone() })
    }

    /// 사이드바에 보이는 줄.
    pub fn rows(&self) -> Result<Vec<SidebarRow>, String> {
        let pages = self.vault.pages().map_err(message)?;
        Ok(pages.into_iter().map(|p| SidebarRow { id: p.id, name: p.name }).collect())
    }

    /// Page의 지금 이름.
    pub fn page_name(&self, id: String) -> Result<String, String> {
        Ok(self.vault.page(&id).map_err(message)?.map(|p| p.name).unwrap_or_default())
    }

    /// `name`이라는 Page를 만들고 그 ID를 돌려준다. 이미 있으면 그 Page의 ID다.
    pub fn create_page(&self, name: String) -> Result<String, String> {
        Ok(self.vault.create_page(&name).map_err(message)?.id)
    }

    /// Page의 이름을 바꾼다. 다른 Page가 쓰는 이름이면 바꾸지 않고 이유를 알린다.
    pub fn rename_page(&self, id: String, name: String) -> Result<(), String> {
        self.vault.rename_page(&id, &name).map_err(message)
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

    /// 선택한 글자를 `mark`로 감싸거나 푼다.
    pub fn wrap(&mut self, mark: String, selections: Vec<Selection>) -> Result<Change, String> {
        self.apply(command::wrap(&self.text, &self.positions(&selections), &mark))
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
        let Some((_, outline)) = &mut self.page else {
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
        self.page.as_mut().map(|(_, outline)| outline).ok_or_else(|| "열린 Page가 없다".to_owned())
    }

    fn write(&mut self) -> Result<(), String> {
        match &self.page {
            Some((page, outline)) => self.vault.save(page, outline).map_err(message),
            None => Err("열린 Page가 없다".to_owned()),
        }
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

impl From<Syntax> for syntax::Syntax {
    fn from(s: Syntax) -> Self {
        match s {
            Syntax::Markdown => Self::Markdown,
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
