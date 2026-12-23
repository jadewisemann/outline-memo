//! Block 트리를 글머리 기호와 들여쓰기 없이 문단으로 이은 글.

use crate::{
    command::{Position, text_start},
    outline::parse,
};

/// 문단으로 이은 글과, 편집기의 줄마다 그 글에서의 줄과 앞에서 뺀 칸.
pub struct Document {
    pub text: String,
    lines: Vec<(usize, usize)>,
}

impl Document {
    pub fn new(text: &str) -> Self {
        let source: Vec<&str> = text.split('\n').collect();
        let (mut out, mut lines) = (Vec::new(), Vec::new());
        for block in parse(text) {
            if !out.is_empty() {
                out.push(String::new());
            }
            for line in block.first..=block.last {
                let cut = text_start(text, line).column;
                lines.push((out.len(), cut));
                // 앞에서 빼는 것은 빈칸과 글머리 기호뿐이라 칸과 바이트가 같다.
                out.push(source[line][cut..].to_owned());
            }
        }
        Self { text: out.join("\n"), lines }
    }

    /// 편집기의 자리가 이 글에서 어디인지.
    pub fn place(&self, at: Position) -> Position {
        let (line, cut) = self.lines.get(at.line).copied().unwrap_or_default();
        Position { line, column: at.column.saturating_sub(cut) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_become_paragraphs() {
        let document = Document::new("- # 제목\n  - 하나\n    이어서\n      들여 쓴 줄\n- 둘");
        assert_eq!(document.text, "# 제목\n\n하나\n이어서\n  들여 쓴 줄\n\n둘");
        assert_eq!(document.place(Position { line: 2, column: 6 }), Position { line: 3, column: 2 });
        assert_eq!(document.place(Position { line: 4, column: 0 }), Position { line: 6, column: 0 });
    }
}
