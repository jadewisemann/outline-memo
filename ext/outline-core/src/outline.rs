//! 편집기 텍스트와 Block 트리 사이의 대응.

use std::collections::{HashMap, HashSet};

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
    /// 자식을 접어 두었는지.
    pub folded: bool,
}

/// 접으면 `start` 아래로 `end`까지 숨는 줄들.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fold {
    pub start: usize,
    pub end: usize,
    pub folded: bool,
}

/// 지운 Block들. 실행 취소로 되살리거나 잘라 낸 것을 붙이면 같은 Block으로 돌아온다.
#[derive(Debug, Default)]
pub struct Removed(HashMap<String, Vec<Block>>);

impl Removed {
    fn put(&mut self, block: Block) {
        if !block.text.is_empty() {
            self.0.entry(block.text.clone()).or_default().push(block);
        }
    }

    fn take(&mut self, text: &str) -> Option<Block> {
        self.0.get_mut(text)?.pop()
    }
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
    pub fn update(&mut self, text: &str, removed: &mut Removed) {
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

        // 새 Block마다 이어받을 원래 Block.
        let mut from: Vec<Option<usize>> = vec![None; next.len()];
        for (i, from) in from.iter_mut().enumerate().take(head) {
            *from = Some(i);
        }
        for i in 0..tail {
            from[next_end + i] = Some(old_end + i);
        }

        let mut used = vec![false; old.len()];
        let mut by_text: HashMap<&str, Vec<usize>> = HashMap::new();
        for i in (head..old_end).rev() {
            by_text.entry(&old[i].text).or_default().push(i);
        }
        for i in head..next_end {
            if let Some(o) = by_text.get_mut(next[i].text.as_str()).and_then(Vec::pop) {
                used[o] = true;
                from[i] = Some(o);
            }
        }
        // 짝지을 원래 Block보다 많이 생긴 만큼만 지웠던 Block에서 찾는다. 있던 Block을
        // 고친 내용이 지웠던 Block과 우연히 같아져도 ID가 바뀌지 않는다.
        let left = (head..old_end).filter(|o| !used[*o]).count();
        let missing = from[head..next_end].iter().filter(|f| f.is_none()).count();
        let mut extra = missing.saturating_sub(left);
        let mut back: Vec<Option<Block>> = vec![None; next.len()];
        for i in head..next_end {
            if extra > 0 && from[i].is_none() {
                back[i] = removed.take(&next[i].text);
                extra -= usize::from(back[i].is_some());
            }
        }
        let mut rest = (head..old_end).filter(|o| !used[*o]);
        for i in head..next_end {
            if from[i].is_none() && back[i].is_none() {
                from[i] = rest.next();
            }
        }
        self.replace(next, &from, old, back, removed);
    }

    /// `next`로 바꾼다. `from[i]`는 이어받을 원래 Block, `back[i]`는 되살릴 Block이다.
    fn replace(
        &mut self,
        next: Vec<Parsed>,
        from: &[Option<usize>],
        old: Vec<Block>,
        back: Vec<Option<Block>>,
        removed: &mut Removed,
    ) {
        self.blocks = next
            .into_iter()
            .zip(from)
            .zip(back)
            .map(|((p, from), back)| match from.map(|o| &old[o]).or(back.as_ref()) {
                Some(old) => p.into_block(old),
                None => Block { id: new_id(), depth: p.depth, text: p.text, folded: false },
            })
            .collect();
        let kept: HashSet<usize> = from.iter().flatten().copied().collect();
        for (_, block) in old.into_iter().enumerate().filter(|(o, _)| !kept.contains(o)) {
            removed.put(block);
        }
        self.drop_empty_folds();
    }

    /// 어느 Block이 어디로 갔는지 아는 변경을 받아들인다. `order[i]`는 새 텍스트의
    /// i번째 Block이 지금 몇 번째인지다(`None`이면 새로 들어온 Block). 내용이 같은
    /// Block이 여럿이어도 ID가 섞이지 않는다.
    pub fn rearrange(&mut self, text: &str, order: &[Option<usize>], removed: &mut Removed) {
        let next = parse(text);
        if next.len() != order.len() {
            return self.update(text, removed);
        }
        let back = next.iter().zip(order).map(|(p, o)| match o {
            Some(_) => None,
            None => removed.take(&p.text),
        });
        let back = back.collect();
        let old = std::mem::take(&mut self.blocks);
        self.replace(next, order, old, back, removed);
    }

    /// 자식이 있는 Block마다 접히는 줄의 범위. 위에서부터 놓인다.
    pub fn folds(&self) -> Vec<Fold> {
        let mut out: Vec<Fold> = Vec::new();
        let mut open: Vec<(usize, Option<usize>)> = Vec::new(); // 깊이, `out`에서의 자리
        let mut line = 0;
        for (n, block) in self.blocks.iter().enumerate() {
            while open.last().is_some_and(|(depth, _)| *depth >= block.depth) {
                if let Some((_, Some(at))) = open.pop() {
                    out[at].end = line - 1;
                }
            }
            line += block.text.matches('\n').count() + 1;
            let parent = self.has_children(n);
            open.push((block.depth, parent.then_some(out.len())));
            if parent {
                out.push(Fold { start: line - 1, end: line - 1, folded: block.folded });
            }
        }
        for at in open.into_iter().filter_map(|(_, at)| at) {
            out[at].end = line - 1;
        }
        out
    }

    /// `line`에 있는 Block의 자식을 접거나 펼친다. 바뀌었으면 `true`.
    pub fn fold(&mut self, line: usize, folded: bool) -> bool {
        let Some(n) = self.block_at(line) else { return false };
        let changed = self.has_children(n) && self.blocks[n].folded != folded;
        if changed {
            self.blocks[n].folded = folded;
        }
        changed
    }

    /// 접힌 줄이 `starts`에서 시작하는 것만이 되게 한다.
    pub fn set_folded(&mut self, starts: &[usize]) {
        let mut line = 0;
        for n in 0..self.blocks.len() {
            line += self.blocks[n].text.matches('\n').count() + 1;
            self.blocks[n].folded = self.has_children(n) && starts.contains(&(line - 1));
        }
    }

    /// `line`을 숨기는 접기를 모두 펼친다.
    pub fn reveal(&mut self, line: usize) {
        let Some(at) = self.block_at(line) else { return };
        let mut depth = self.blocks[at].depth;
        for block in self.blocks[..at].iter_mut().rev() {
            if block.depth < depth {
                depth = block.depth;
                block.folded = false;
            }
        }
    }

    /// `line`이 든 Block의 ID.
    pub fn id_at(&self, line: usize) -> Option<&str> {
        Some(&self.blocks[self.block_at(line)?].id)
    }

    /// ID가 `id`인 Block의 첫 줄.
    pub fn line_of(&self, id: &str) -> Option<usize> {
        let at = self.blocks.iter().position(|b| b.id == id)?;
        Some(self.blocks[..at].iter().map(|b| b.text.matches('\n').count() + 1).sum())
    }

    fn block_at(&self, line: usize) -> Option<usize> {
        let mut last = 0;
        self.blocks.iter().position(|b| {
            last += b.text.matches('\n').count() + 1;
            line < last
        })
    }

    fn has_children(&self, n: usize) -> bool {
        self.blocks.get(n + 1).is_some_and(|next| next.depth > self.blocks[n].depth)
    }

    /// 자식이 없어진 Block은 접힌 채로 두지 않는다. 나중에 생긴 자식이 숨지 않는다.
    fn drop_empty_folds(&mut self) {
        for n in 0..self.blocks.len() {
            if self.blocks[n].folded && !self.has_children(n) {
                self.blocks[n].folded = false;
            }
        }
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

impl Parsed {
    /// 원래 Block `old`를 이어받은 Block.
    fn into_block(self, old: &Block) -> Block {
        Block { id: old.id.clone(), depth: self.depth, text: self.text, folded: old.folded }
    }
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
        o.update(text, &mut Removed::default());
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
        o.update("- 하나\n- 둘둘\n- 셋", &mut Removed::default());
        assert_eq!(ids(&o), before);
    }

    #[test]
    fn a_new_block_gets_a_new_id_and_the_others_keep_theirs() {
        let mut o = outline("- 하나\n- 둘");
        let before = ids(&o);
        o.update("- 하나\n- \n- 둘", &mut Removed::default());
        let after = ids(&o);
        assert_eq!([&after[0], &after[2]], [&before[0], &before[1]]);
        assert!(!before.contains(&after[1]));
    }

    #[test]
    fn removing_a_block_keeps_the_others() {
        let mut o = outline("- 하나\n- 둘\n- 셋");
        let before = ids(&o);
        o.update("- 하나\n- 셋", &mut Removed::default());
        assert_eq!(ids(&o), [before[0].clone(), before[2].clone()]);
    }

    #[test]
    fn folds_hide_the_children_and_not_the_lines_of_a_block() {
        let mut o = outline("- 가\n  둘째 줄\n  - 나\n    - 다\n  - 라\n- 마");
        let at = |f: &Fold| (f.start, f.end, f.folded);
        assert_eq!(o.folds().iter().map(at).collect::<Vec<_>>(), [(1, 4, false), (2, 3, false)]);
        assert!(o.fold(0, true));
        assert!(!o.fold(0, true));
        assert!(!o.fold(5, true));
        assert_eq!(o.folds().iter().map(at).collect::<Vec<_>>(), [(1, 4, true), (2, 3, false)]);
        o.fold(2, true);
        o.reveal(3);
        assert!(o.folds().iter().all(|f| !f.folded));
    }

    #[test]
    fn a_fold_follows_its_block_and_goes_with_its_last_child() {
        let mut o = outline("- 가\n  - 나\n- 다");
        o.fold(0, true);
        o.update("- 가나\n  - 나\n- 다", &mut Removed::default());
        o.update("- 위\n- 가나\n  - 나\n- 다", &mut Removed::default());
        assert_eq!(o.folds(), [Fold { start: 1, end: 2, folded: true }]);
        o.update("- 위\n- 가나\n- 다", &mut Removed::default());
        o.update("- 위\n- 가나\n  - 다", &mut Removed::default());
        assert_eq!(o.folds(), [Fold { start: 1, end: 2, folded: false }]);
    }

    #[test]
    fn a_removed_block_comes_back_with_its_id() {
        let mut removed = Removed::default();
        let mut o = Outline::default();
        o.update("- 하나\n- 둘\n- 셋", &mut removed);
        let before = ids(&o);
        o.update("- 셋", &mut removed);
        // 남은 Block을 지운 것과 같은 내용으로 고쳐도 다른 Block이 되지 않는다.
        o.update("- 둘", &mut removed);
        assert_eq!(ids(&o), [before[2].clone()]);
        o.update("- 하나\n- 둘\n- 셋", &mut removed);
        assert_eq!(ids(&o)[0], before[0]);

        // 다른 Page에 붙여도 같다.
        let mut other = outline("- 넷");
        o.update("- 둘\n- 셋", &mut removed);
        other.update("- 넷\n- 하나", &mut removed);
        assert_eq!(ids(&other)[1], before[0]);
    }
}
