//! 편집기 텍스트와 Block 트리 사이의 대응.

use std::collections::HashMap;

/// 들여쓰기 한 단계의 칸 수.
pub const INDENT: usize = 2;
pub(crate) const BULLET: &str = "- ";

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
        let same = |b: &Block, p: &Parsed| b.depth == p.depth && b.text == p.text;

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
            if let Some(o) = by_text.get_mut(next[i].text.as_str()).and_then(Vec::pop) {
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
            .map(|(p, id)| Block { id: id.unwrap_or_else(new_id), depth: p.depth, text: p.text })
            .collect();
    }

    /// Block의 수가 그대로인 변경을 받아들인다. `order[i]`는 새 텍스트의 i번째 Block이
    /// 지금 몇 번째인지다. 내용이 같은 Block이 여럿이어도 ID가 섞이지 않는다.
    pub fn rearrange(&mut self, text: &str, order: &[usize]) {
        let next = parse(text);
        if next.len() != order.len() || order.len() != self.blocks.len() {
            return self.update(text);
        }
        self.blocks = next
            .into_iter()
            .zip(order)
            .map(|(p, &o)| Block { id: self.blocks[o].id.clone(), depth: p.depth, text: p.text })
            .collect();
    }
}

/// 기기와 무관한 고유 ID.
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

pub(crate) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `- `로 시작하는 줄이면 깊이와 내용.
pub(crate) fn bullet(line: &str) -> Option<(usize, &str)> {
    let indent = indent_of(line);
    let rest = &line[indent..];
    let text = rest.strip_prefix(BULLET).or_else(|| (rest == "-").then_some(""))?;
    Some((indent / INDENT, text))
}

/// 텍스트에서 읽은 Block 하나.
pub(crate) struct Parsed {
    pub depth: usize,
    pub text: String,
    /// 첫 줄과 마지막 줄.
    pub first: usize,
    pub last: usize,
}

pub(crate) fn parse(text: &str) -> Vec<Parsed> {
    let mut out: Vec<Parsed> = Vec::new();
    for (n, line) in text.split('\n').enumerate() {
        if let Some((depth, text)) = bullet(line) {
            out.push(Parsed { depth, text: text.to_owned(), first: n, last: n });
        } else if let Some(block) = out.last_mut() {
            let strip = indent_of(line).min((block.depth + 1) * INDENT);
            block.text.push('\n');
            block.text.push_str(&line[strip..]);
            block.last = n;
        } else {
            out.push(Parsed { depth: 0, text: line.to_owned(), first: n, last: n });
        }
    }
    out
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

}
