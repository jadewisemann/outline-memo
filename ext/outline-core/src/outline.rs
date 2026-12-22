//! 편집기 텍스트와 Block 트리 사이의 대응.

use std::collections::HashMap;

/// 들여쓰기 한 단계의 칸 수.
pub const INDENT: usize = 2;
const BULLET: &str = "- ";

/// Page 안에 보이는 순서대로 놓인 Block 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: String,
    pub depth: usize,
    /// 여러 줄이면 `\n`으로 잇는다. 들여쓰기와 `- `는 넣지 않는다.
    pub text: String,
}

/// Page 하나의 Block들. 텍스트가 바뀌어도 같은 Block은 ID를 유지한다.
#[derive(Debug, Default, Clone)]
pub struct Outline {
    blocks: Vec<Block>,
}

impl Outline {
    pub fn new(blocks: Vec<Block>) -> Self {
        Outline { blocks }
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// 편집기에 보이는 텍스트.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (n, block) in self.blocks.iter().enumerate() {
            if n > 0 {
                out.push('\n');
            }
            let indent = " ".repeat(block.depth * INDENT);
            for (i, line) in block.text.split('\n').enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str(&indent);
                out.push_str(if i == 0 { BULLET } else { "  " });
                out.push_str(line);
            }
        }
        out
    }

    /// 편집기의 새 텍스트를 받아들인다. 앞뒤로 그대로인 Block을 먼저 맞추고,
    /// 바뀐 구간에서는 내용이 같은 것, 그다음 순서대로 짝지어 ID를 물려준다.
    pub fn update(&mut self, text: &str) {
        let next = parse(text);
        let old = std::mem::take(&mut self.blocks);
        let same = |b: &Block, p: &(usize, String)| b.depth == p.0 && b.text == p.1;

        let head = old.iter().zip(&next).take_while(|(b, p)| same(b, p)).count();
        let tail = old[head..]
            .iter()
            .rev()
            .zip(next[head..].iter().rev())
            .take_while(|(b, p)| same(b, p))
            .count();
        let (old_end, next_end) = (old.len() - tail, next.len() - tail);

        let mut ids: Vec<Option<String>> = vec![None; next.len()];
        for i in 0..head {
            ids[i] = Some(old[i].id.clone());
        }
        for i in 0..tail {
            ids[next_end + i] = Some(old[old_end + i].id.clone());
        }

        let mut used = vec![false; old.len()];
        let mut by_text: HashMap<&str, Vec<usize>> = HashMap::new();
        for i in (head..old_end).rev() {
            by_text.entry(&old[i].text).or_default().push(i);
        }
        for i in head..next_end {
            if let Some(o) = by_text.get_mut(next[i].1.as_str()).and_then(Vec::pop) {
                used[o] = true;
                ids[i] = Some(old[o].id.clone());
            }
        }
        let mut rest = (head..old_end).filter(|o| !used[*o]);
        for id in &mut ids[head..next_end] {
            if id.is_none() {
                *id = rest.next().map(|o| old[o].id.clone());
            }
        }

        self.blocks = next
            .into_iter()
            .zip(ids)
            .map(|((depth, text), id)| Block { id: id.unwrap_or_else(new_id), depth, text })
            .collect();
    }
}

/// 기기와 무관한 고유 ID.
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `- `로 시작하는 줄이면 깊이와 내용.
fn bullet(line: &str) -> Option<(usize, &str)> {
    let indent = indent_of(line);
    let rest = &line[indent..];
    let text = rest.strip_prefix(BULLET).or_else(|| (rest == "-").then_some(""))?;
    Some((indent / INDENT, text))
}

fn parse(text: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for line in text.split('\n') {
        if let Some((depth, text)) = bullet(line) {
            out.push((depth, text.to_owned()));
        } else if let Some((depth, text)) = out.last_mut() {
            let strip = indent_of(line).min((*depth + 1) * INDENT);
            text.push('\n');
            text.push_str(&line[strip..]);
        } else {
            out.push((0, line.to_owned()));
        }
    }
    out
}

/// `line`번째 줄이 속한 Block과 같은 깊이로 새 Block을 시작하는 글자.
fn new_block_prefix(text: &str, line: usize) -> String {
    let lines: Vec<&str> = text.split('\n').take(line + 1).collect();
    let depth = lines.iter().rev().find_map(|l| bullet(l)).map_or(0, |(d, _)| d);
    format!("{}{BULLET}", " ".repeat(depth * INDENT))
}

/// 편집기 텍스트의 한 자리에 넣을 글자. 칸은 UTF-16 단위다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insertion {
    pub line: usize,
    pub column: usize,
    pub text: String,
}

/// (`line`, `column`)에서 Enter를 눌렀을 때 새 Block을 만드는 글자와 넣을 자리.
pub fn enter(text: &str, line: usize, column: usize) -> Insertion {
    let prefix = new_block_prefix(text, line);
    let on_bullet = text.split('\n').nth(line).and_then(bullet).is_some();
    if on_bullet && column < prefix.len() {
        Insertion { line, column: 0, text: format!("{prefix}\n") }
    } else {
        Insertion { line, column, text: format!("\n{prefix}") }
    }
}

/// 편집기가 스스로 줄을 바꿨으면, 그 줄을 새 Block으로 만들 글자.
///
/// macOS에서 한글을 조합하는 중에 누른 Enter는 앱의 키 등록을 거치지 않고 편집기의
/// 줄바꿈으로 들어온다. 조합하던 글자와 함께 한 번에 들어올 수도 있다.
pub fn block_for_newline(prev: &str, next: &str) -> Option<Insertion> {
    let added_len = next.len().checked_sub(prev.len()).filter(|n| *n > 0)?;
    // 뒤에서부터 맞춘다. 이미 있던 줄바꿈 앞에서 줄을 바꿔도 새로 생긴 줄을 가리킨다.
    let mut suffix = prev
        .bytes()
        .rev()
        .zip(next.bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !prev.is_char_boundary(prev.len() - suffix) || !next.is_char_boundary(next.len() - suffix) {
        suffix -= 1;
    }
    let start = prev.len() - suffix;
    if !next.starts_with(&prev[..start]) {
        return None;
    }
    let typed = next[start..start + added_len].strip_suffix('\n')?;
    if typed.contains('\n') {
        return None;
    }
    let line = next[..start + added_len].matches('\n').count();
    Some(Insertion { line, column: 0, text: new_block_prefix(next, line - 1) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(text: &str) -> Outline {
        let mut o = Outline::default();
        o.update(text);
        o
    }
    fn ids(o: &Outline) -> Vec<String> {
        o.blocks().iter().map(|b| b.id.clone()).collect()
    }

    #[test]
    fn text_round_trips() {
        let text = "- 하나\n  - 둘\n    이어지는 줄\n    - 셋\n- 넷";
        let o = outline(text);
        assert_eq!(o.blocks().len(), 4);
        assert_eq!(o.blocks()[1].text, "둘\n이어지는 줄");
        assert_eq!(o.to_text(), text);
    }

    #[test]
    fn a_line_without_a_bullet_at_the_top_is_a_block() {
        assert_eq!(outline("제목\n- 하나").to_text(), "- 제목\n- 하나");
        assert_eq!(outline("").to_text(), "- ");
    }

    #[test]
    fn typing_keeps_ids() {
        let mut o = outline("- 하나\n- 둘\n- 셋");
        let before = ids(&o);
        o.update("- 하나\n- 둘둘\n- 셋");
        assert_eq!(ids(&o), before);
    }

    #[test]
    fn a_new_block_gets_a_new_id_and_the_others_keep_theirs() {
        let mut o = outline("- 하나\n- 둘");
        let before = ids(&o);
        o.update("- 하나\n- \n- 둘");
        let after = ids(&o);
        assert_eq!([&after[0], &after[2]], [&before[0], &before[1]]);
        assert!(!before.contains(&after[1]));
    }

    #[test]
    fn removing_a_block_keeps_the_others() {
        let mut o = outline("- 하나\n- 둘\n- 셋");
        let before = ids(&o);
        o.update("- 하나\n- 셋");
        assert_eq!(ids(&o), [before[0].clone(), before[2].clone()]);
    }

    fn at(line: usize, text: &str) -> Option<Insertion> {
        Some(Insertion { line, column: 0, text: text.to_owned() })
    }

    #[test]
    fn enter_before_the_bullet_starts_a_block_above() {
        let text = "- 가\n  - 나\n    다";
        assert_eq!(enter(text, 1, 5).text, "\n  - ");
        assert_eq!(enter(text, 2, 0).text, "\n  - ");
        assert_eq!(enter(text, 1, 0), at(1, "  - \n").unwrap());
        assert_eq!(enter(text, 1, 3), at(1, "  - \n").unwrap());
        assert_eq!(enter(text, 1, 4).text, "\n  - ");
    }

    #[test]
    fn a_newline_from_the_editor_starts_a_block() {
        assert_eq!(block_for_newline("- 한글", "- 한글\n"), at(1, "- "));
        assert_eq!(block_for_newline("  - 한", "  - 한\n"), at(1, "  - "));
        // 다음 줄이 이미 있을 때, Block 가운데에서, 글자와 함께 들어올 때.
        assert_eq!(block_for_newline("- 가\n- 나", "- 가\n\n- 나"), at(1, "- "));
        assert_eq!(block_for_newline("- 가나", "- 가\n나"), at(1, "- "));
        assert_eq!(block_for_newline("- ", "- 한\n"), at(1, "- "));
    }

    #[test]
    fn other_edits_do_not_start_a_block() {
        assert_eq!(block_for_newline("- 가", "- 가\n- "), None);
        assert_eq!(block_for_newline("- 가", "- 가나"), None);
        assert_eq!(block_for_newline("- 가\n- 나", "- 가"), None);
        assert_eq!(block_for_newline("- 가", "- 가\n나\n"), None);
    }
}
