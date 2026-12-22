//! 앱의 Core. 화면(TSX)은 `outline-core`에서 [`Vault`]를 가져다 쓴다.

mod outline;
mod vault;

use std::path::PathBuf;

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

/// 편집기 텍스트의 한 자리에 이어 넣을 글자.
#[derive(Debug, Clone, JsObject)]
pub struct Insertion {
    pub line: u32,
    pub column: u32,
    pub text: String,
}

impl From<outline::Insertion> for Insertion {
    fn from(i: outline::Insertion) -> Self {
        Insertion { line: i.line as u32, column: i.column as u32, text: i.text }
    }
}

/// 열려 있는 Vault. 한 번에 Page 하나를 편집한다.
#[class]
pub struct Vault {
    vault: vault::Vault,
    page: Option<(String, Outline)>,
    text: String,
}

#[class]
impl Vault {
    /// `path`의 Vault를 연다. 없으면 만든다.
    pub fn new(path: String) -> Result<Self, String> {
        let vault = vault::Vault::open(&PathBuf::from(path)).map_err(message)?;
        Ok(Vault { vault, page: None, text: String::new() })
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
        self.page = Some((page.id.clone(), outline));
        Ok(OpenPage { id: page.id, name: page.name, text: self.text.clone() })
    }

    /// (`line`, `column`)에서 Enter를 눌렀을 때 새 Block을 만드는 글자와 넣을 자리.
    /// 글머리 기호보다 앞이면 그 Block 위에 만든다.
    pub fn enter(&self, line: u32, column: u32) -> Insertion {
        outline::enter(&self.text, line as usize, column as usize).into()
    }

    /// 편집기의 새 텍스트를 저장한다. 편집기가 스스로 줄을 바꿨으면 새 Block을 만들
    /// 글자를 돌려준다.
    pub fn edit(&mut self, text: String) -> Result<Option<Insertion>, String> {
        let Some((page, outline)) = &mut self.page else {
            return Err("열린 Page가 없다".to_owned());
        };
        let insertion = outline::block_for_newline(&self.text, &text);
        outline.update(&text);
        self.vault.save(page, outline).map_err(message)?;
        self.text = text;
        Ok(insertion.map(Into::into))
    }
}

fn message(error: rusqlite::Error) -> String {
    error.to_string()
}
