//! 앱의 Core. 화면(TSX)은 `outline-core`에서 [`Vault`]를 가져다 쓴다.

mod command;
mod outline;
mod vault;

use std::{collections::VecDeque, path::PathBuf};

use command::RawNewline;
use nsh_core::prelude::*;
use outline::Outline;

#[native_module("outline-core")]
fn native(registry: &mut Registry) {
    registry.class::<Vault>();
}

/// 편집기에 띄울 Page.
#[derive(Debug, Clone, JsObject)]
pub struct OpenPage {
    pub id: String,
    pub name: String,
    pub text: String,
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
}

#[derive(Debug, Clone, Copy, JsObject)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, Copy, JsObject)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, Copy, JsObject)]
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
    pub selection: Selection,
    /// 적용하기 전에 편집기의 마지막 편집을 실행 취소해야 하는지.
    pub undo: bool,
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
}

#[class]
impl Vault {
    /// `path`의 Vault를 연다. 없으면 만든다.
    pub fn new(path: String) -> Result<Self, String> {
        let vault = vault::Vault::open(&PathBuf::from(path)).map_err(message)?;
        Ok(Vault { vault, page: None, text: String::new(), expected: VecDeque::new() })
    }

    /// 처음 실행할 때 쓰는 Vault 파일의 경로.
    pub fn default_path() -> Result<String, String> {
        let home = std::env::var("HOME").map_err(|e| e.to_string())?;
        Ok(format!("{home}/Library/Application Support/outline-memo/personal.db"))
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
            outline.update("");
        }
        self.text = outline.to_text();
        self.expected.clear();
        self.page = Some((page.id.clone(), outline));
        Ok(OpenPage { id: page.id, name: page.name, text: self.text.clone() })
    }

    /// `selection`에서 `command`를 실행하고 저장한다. 할 일이 없으면 `null`.
    pub fn run(&mut self, command: BlockCommand, selection: Selection) -> Result<Option<Change>, String> {
        let Some(change) = command::run(command.into(), &self.text, selection.into()) else {
            return Ok(None);
        };
        let text = command::apply(&self.text, &change.edits);
        self.save(&text, change.order.as_deref())?;
        self.expected.push_back(text);
        Ok(Some(change.into()))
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
                let change = self.run(BlockCommand::NewBlock, caret(at))?;
                Ok(change.map(|c| Change { undo: true, ..c }))
            }
            // 되돌리면 함께 들어온 글자까지 사라지므로, 새로 생긴 줄만 Block으로 바꾼다.
            Some(RawNewline::WithText { line }) => {
                self.save(&text, None)?;
                self.run(BlockCommand::NewBlock, caret(command::Position { line, column: 0 }))
            }
            None => {
                self.save(&text, None)?;
                Ok(None)
            }
        }
    }
}

impl Vault {
    fn save(&mut self, text: &str, order: Option<&[usize]>) -> Result<(), String> {
        let Some((page, outline)) = &mut self.page else {
            return Err("열린 Page가 없다".to_owned());
        };
        match order {
            Some(order) => outline.rearrange(text, order),
            None => outline.update(text),
        }
        self.vault.save(page, outline).map_err(message)?;
        self.text = text.to_owned();
        Ok(())
    }
}

fn caret(at: command::Position) -> Selection {
    Selection { anchor: at.into(), head: at.into() }
}

fn message(error: rusqlite::Error) -> String {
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

impl From<command::Change> for Change {
    fn from(c: command::Change) -> Self {
        let edits = c
            .edits
            .into_iter()
            .map(|e| TextEdit { range: Range { start: e.start.into(), end: e.end.into() }, text: e.text })
            .collect();
        Self { edits, selection: c.selection.into(), undo: false }
    }
}
