//! Vault와 분리된 TOML 설정 파일. 어떤 값이 있어야 하는지는 화면이 알고, 여기서는
//! 읽고 고쳐 쓰기만 한다. 사용자가 쓴 주석과 순서는 남긴다.

use std::{fs, io::ErrorKind, path::PathBuf};

use toml_edit::{DocumentMut, Item, Table, Value};

pub struct Settings {
    path: PathBuf,
    /// 마지막으로 읽거나 쓴 파일의 내용.
    seen: String,
    document: DocumentMut,
    /// 지금 파일을 읽을 수 없는 이유.
    error: Option<String>,
}

impl Settings {
    pub fn open(path: PathBuf) -> Self {
        let mut settings =
            Settings { path, seen: String::new(), document: DocumentMut::new(), error: None };
        settings.reload();
        settings
    }

    /// 파일이 바뀌었으면 다시 읽고 `true`. 읽을 수 없으면 있던 설정을 그대로 쓴다.
    pub fn reload(&mut self) -> bool {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            Err(e) => {
                let error = Some(e.to_string());
                let changed = self.error != error;
                self.error = error;
                return changed;
            }
        };
        if text == self.seen && self.error.is_none() {
            return false;
        }
        let was = (std::mem::replace(&mut self.seen, text), self.error.take());
        match self.seen.parse() {
            Ok(document) => self.document = document,
            Err(e) => self.error = Some(e.to_string()),
        }
        was != (self.seen.clone(), self.error.clone())
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// 설정 전체를 JSON으로.
    pub fn json(&self) -> String {
        let table: toml::Table = toml::from_str(&self.document.to_string()).unwrap_or_default();
        serde_json::to_string(&table).unwrap_or_else(|_| "{}".to_owned())
    }

    /// `keys`가 가리키는 값을 `value`(JSON)로 바꾸고 저장한다. `None`이면 지운다.
    pub fn set(&mut self, keys: &[String], value: Option<&str>) -> Result<(), String> {
        self.reload();
        if let Some(error) = &self.error {
            return Err(format!("설정 파일을 먼저 고쳐야 한다: {error}"));
        }
        let (last, parents) = keys.split_last().ok_or("바꿀 설정이 없다")?;
        let mut table: &mut Table = self.document.as_table_mut();
        for key in parents {
            let item = table.entry(key).or_insert_with(|| {
                let mut table = Table::new();
                table.set_implicit(true);
                Item::Table(table)
            });
            if !item.is_table() {
                *item = Item::Table(Table::new());
            }
            table = item.as_table_mut().ok_or("설정의 모양이 다르다")?;
        }
        match value {
            Some(json) => {
                let value: toml::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
                let value: Value = value.to_string().parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
                table[last.as_str()] = Item::Value(value);
            }
            None => {
                table.remove(last);
            }
        }
        let text = self.document.to_string();
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::write(&self.path, &text).map_err(|e| e.to_string())?;
        self.seen = text;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| (*k).to_owned()).collect()
    }

    #[test]
    fn a_change_keeps_what_the_user_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("새 폴더/settings.toml");
        let mut settings = Settings::open(path.clone());
        assert_eq!(settings.json(), "{}");
        settings.set(&keys(&["plugins", "markdown"]), Some("false")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[plugins]\nmarkdown = false\n");

        fs::write(&path, "# 내 설정\n[keys]\n\"block.indent\" = \"mod+]\" # 익숙한 키\n").unwrap();
        settings.set(&keys(&["keys", "block.outdent"]), Some("\"mod+[\"")).unwrap();
        settings.set(&keys(&["themes", "밤", "heading_scale"]), Some("[1.5, 1.2]")).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# 내 설정\n[keys]\n\"block.indent\" = \"mod+]\" # 익숙한 키\n"), "{text}");
        let again = Settings::open(path);
        assert_eq!(again.json(), settings.json());
        assert!(again.json().contains("\"heading_scale\":[1.5,1.2]"), "{}", again.json());
        settings.set(&keys(&["keys", "block.indent"]), None).unwrap();
        assert!(!settings.json().contains("block.indent"));
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "[plugins]\nmarkdown = false\n").unwrap();
        let mut settings = Settings::open(path.clone());
        assert!(!settings.reload());
        fs::write(&path, "[plugins\n").unwrap();
        assert!(settings.reload());
        assert!(!settings.reload());
        assert!(settings.error().is_some());
        assert_eq!(settings.json(), "{\"plugins\":{\"markdown\":false}}");
        assert!(settings.set(&keys(&["a"]), Some("1")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[plugins\n");
        fs::write(&path, "[plugins]\n").unwrap();
        assert!(settings.reload());
        assert!(settings.error().is_none());
    }
}
