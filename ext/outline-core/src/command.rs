//! Block 구조를 바꾸는 명령. 편집기에 한 번에 넣을 수정과 그 뒤의 선택을 계산한다.
//! 열은 편집기와 같이 UTF-16 단위다.

use crate::outline::{BULLET, INDENT, Parsed, bullet, indent_of, parse};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    fn caret(line: usize, column: usize) -> Self {
        let at = Position { line, column };
        Selection { anchor: at, head: at }
    }

    fn range(&self) -> (Position, Position) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    fn map(&self, f: impl Fn(Position) -> Position) -> Self {
        Selection { anchor: f(self.anchor), head: f(self.head) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: Position,
    pub end: Position,
    pub text: String,
}

/// 명령 하나의 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// 앞에서부터, 서로 겹치지 않는다.
    pub edits: Vec<Edit>,
    pub selection: Selection,
    /// Block의 수가 그대로면, 새로 놓인 순서대로 원래 몇 번째 Block이었는지.
    pub order: Option<Vec<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// 같은 깊이에 새 Block을 만든다.
    NewBlock,
    /// Block 안에서 줄을 바꾼다.
    LineBreak,
    Indent,
    Outdent,
    MoveUp,
    MoveDown,
}

/// `text`의 `selection`에서 `command`를 실행한다. 할 일이 없으면 `None`.
/// `folded`는 자식을 접어 둔 Block의 번호다.
pub fn run(command: Command, text: &str, selection: Selection, folded: &[usize]) -> Option<Change> {
    let page = Page { lines: text.split('\n').collect(), blocks: parse(text), folded };
    match command {
        Command::NewBlock => Some(page.new_block(selection)),
        Command::LineBreak => Some(page.line_break(selection)),
        Command::Indent => page.indent(selection),
        Command::Outdent => page.outdent(selection),
        Command::MoveUp => page.move_up(selection),
        Command::MoveDown => page.move_down(selection),
    }
}

/// `edits`를 적용한 텍스트.
pub fn apply(text: &str, edits: &[Edit]) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for line in &lines {
        starts.push(at);
        at += line.len() + 1;
    }
    let offset = |p: Position| starts[p.line] + byte_column(lines[p.line], p.column);
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for edit in edits {
        out.push_str(&text[from..offset(edit.start)]);
        out.push_str(&edit.text);
        from = offset(edit.end);
    }
    out.push_str(&text[from..]);
    out
}

/// 편집기가 스스로 바꾼 줄.
#[derive(Debug, PartialEq, Eq)]
pub enum RawNewline {
    /// 줄바꿈 하나만 들어왔다. `at`은 줄을 바꾼 자리로, 바꾸기 전 텍스트를 기준으로 한다.
    Lone { at: Position },
    /// 다른 글자와 함께 들어왔다(붙여넣기). `line`은 새로 생긴 줄이다.
    WithText { line: usize },
}

/// 편집기가 스스로 줄을 바꿨는지 찾는다.
///
/// macOS에서 한글을 조합하는 중에 누른 Enter는 앱의 키 등록을 거치지 않고 편집기의
/// 줄바꿈으로 들어온다.
pub fn raw_newline(prev: &str, next: &str) -> Option<RawNewline> {
    let added = next.len().checked_sub(prev.len()).filter(|n| *n > 0)?;
    // 뒤에서부터 맞춘다. 이미 있던 줄바꿈 앞에서 줄을 바꿔도 새로 생긴 줄을 가리킨다.
    let mut suffix = prev.bytes().rev().zip(next.bytes().rev()).take_while(|(a, b)| a == b).count();
    while !prev.is_char_boundary(prev.len() - suffix) || !next.is_char_boundary(next.len() - suffix) {
        suffix -= 1;
    }
    let start = prev.len() - suffix;
    if !next.starts_with(&prev[..start]) {
        return None;
    }
    let end = start + added;
    let typed = next[start..end].strip_suffix('\n')?;
    // 이미 Block이나 이어지는 줄의 모양이면 편집기가 줄만 바꾼 것이 아니다.
    let line = next[end..].split('\n').next().unwrap_or_default();
    if typed.contains('\n') || bullet(line).is_some() || indent_of(line) >= INDENT {
        return None;
    }
    let before = &next[..end - 1];
    let line = before.matches('\n').count();
    if !typed.is_empty() {
        return Some(RawNewline::WithText { line: line + 1 });
    }
    let line_start = before.rfind('\n').map_or(0, |n| n + 1);
    Some(RawNewline::Lone { at: Position { line, column: utf16(&before[line_start..]) } })
}

fn utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte_column(line: &str, column: usize) -> usize {
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units >= column {
            return i;
        }
        units += c.len_utf16();
    }
    line.len()
}

struct Page<'a> {
    lines: Vec<&'a str>,
    blocks: Vec<Parsed>,
    folded: &'a [usize],
}

/// 함께 움직이는 Block들: 선택이 닿은 Block과 그 자식. 양 끝을 포함한다.
#[derive(Clone, Copy)]
struct Group {
    first: usize,
    last: usize,
    /// 가장 얕은 깊이.
    depth: usize,
}

impl Page<'_> {
    fn block_at(&self, line: usize) -> usize {
        self.blocks.partition_point(|b| b.last < line).min(self.blocks.len() - 1)
    }

    fn group(&self, selection: Selection) -> Group {
        let (start, end) = selection.range();
        let (first, touched) = (self.block_at(start.line), self.block_at(end.line));
        let depth = self.blocks[first..=touched].iter().map(|b| b.depth).min().unwrap_or(0);
        Group { first, last: self.subtree_end(touched, depth), depth }
    }

    /// `block` 뒤로 `depth`보다 깊은 Block이 이어지는 마지막.
    fn subtree_end(&self, block: usize, depth: usize) -> usize {
        let deeper = self.blocks[block + 1..].iter().take_while(|b| b.depth > depth).count();
        block + deeper
    }

    fn lines_of(&self, first: usize, last: usize) -> (usize, usize) {
        (self.blocks[first].first, self.blocks[last].last)
    }

    fn end_of(&self, line: usize) -> Position {
        Position { line, column: utf16(self.lines[line]) }
    }

    /// `line`에서 내용이 시작하는 열.
    fn text_column(&self, line: usize) -> usize {
        let text = self.lines[line];
        if bullet(text).is_some() {
            (indent_of(text) + BULLET.len()).min(text.len())
        } else {
            indent_of(text).min((self.blocks[self.block_at(line)].depth + 1) * INDENT)
        }
    }

    fn new_block(&self, selection: Selection) -> Change {
        let (start, end) = selection.range();
        let line = start.line;
        let prefix = format!("{}{BULLET}", " ".repeat(self.blocks[self.block_at(line)].depth * INDENT));
        let text_column = self.text_column(line);
        let on_bullet = bullet(self.lines[line]).is_some();
        let at = |column| Position { line, column };

        if start == end && on_bullet && start.column < text_column {
            // 글머리 기호보다 앞: 이 Block 위에 만든다.
            return Change {
                edits: vec![Edit { start: at(0), end: at(0), text: format!("{prefix}\n") }],
                selection: Selection::caret(line + 1, start.column),
                order: None,
            };
        }
        if start == end && !on_bullet && line > 0 && start.column <= text_column {
            // 이어지는 줄의 맨 앞: 그 줄부터 새 Block이 된다.
            let selection = Selection::caret(line, prefix.len());
            return Change {
                edits: vec![Edit { start: at(0), end: at(text_column), text: prefix }],
                selection,
                order: None,
            };
        }
        let block = self.block_at(line);
        if self.folded.contains(&block) && end.line <= self.blocks[block].last {
            return self.split_after_children(block, start, end, prefix);
        }
        self.split(start, end, prefix)
    }

    /// 자식을 접어 둔 Block을 나눈다. 뒷부분은 숨은 자식들 다음에 놓여, 자식이 새
    /// Block으로 넘어가지 않는다.
    fn split_after_children(&self, block: usize, start: Position, end: Position, prefix: String) -> Change {
        let start = Position { column: start.column.max(self.text_column(start.line)), ..start };
        let end = end.max(start);
        let last = self.blocks[block].last;
        let below = self.end_of(self.blocks[self.subtree_end(block, self.blocks[block].depth)].last);
        let first = &self.lines[end.line][byte_column(self.lines[end.line], end.column)..];
        let rest = [&[first], &self.lines[end.line + 1..=last]].concat().join("\n");
        let removed = last - start.line;
        Change {
            selection: Selection::caret(below.line - removed + 1, prefix.len()),
            edits: vec![
                Edit { start, end: self.end_of(last), text: String::new() },
                Edit { start: below, end: below, text: format!("\n{prefix}{rest}") },
            ],
            order: None,
        }
    }

    fn line_break(&self, selection: Selection) -> Change {
        let (start, end) = selection.range();
        let depth = self.blocks[self.block_at(start.line)].depth;
        self.split(start, end, " ".repeat((depth + 1) * INDENT))
    }

    /// 선택한 글자를 지우고 `prefix`로 시작하는 줄로 나눈다.
    fn split(&self, start: Position, end: Position, prefix: String) -> Change {
        let start = Position { column: start.column.max(self.text_column(start.line)), ..start };
        Change {
            selection: Selection::caret(start.line + 1, prefix.len()),
            edits: vec![Edit { start, end: end.max(start), text: format!("\n{prefix}") }],
            order: None,
        }
    }

    fn indent(&self, selection: Selection) -> Option<Change> {
        let group = self.group(selection);
        // 바로 위에 같은 깊이의 형제가 있어야 그 자식이 될 수 있다.
        let previous = self.blocks.get(group.first.checked_sub(1)?)?;
        if self.blocks[group.first].depth > previous.depth {
            return None;
        }
        let (first, last) = self.lines_of(group.first, group.last);
        let edits = (first..=last)
            .map(|line| {
                let at = Position { line, column: 0 };
                Edit { start: at, end: at, text: " ".repeat(INDENT) }
            })
            .collect();
        let selection = selection.map(|p| Position { column: p.column + INDENT, ..p });
        Some(self.in_place(edits, selection))
    }

    fn outdent(&self, selection: Selection) -> Option<Change> {
        let group = self.group(selection);
        if group.depth == 0 {
            return None;
        }
        let removed = |line: usize| indent_of(self.lines[line]).min(INDENT);
        let (first, last) = self.lines_of(group.first, group.last);
        let edits = (first..=last)
            .filter(|line| removed(*line) > 0)
            .map(|line| Edit {
                start: Position { line, column: 0 },
                end: Position { line, column: removed(line) },
                text: String::new(),
            })
            .collect();
        let selection =
            selection.map(|p| Position { column: p.column.saturating_sub(removed(p.line)), ..p });
        Some(self.in_place(edits, selection))
    }

    fn in_place(&self, edits: Vec<Edit>, selection: Selection) -> Change {
        Change { edits, selection, order: Some((0..self.blocks.len()).collect()) }
    }

    fn move_up(&self, selection: Selection) -> Option<Change> {
        let group = self.group(selection);
        let above = self.blocks[..group.first].iter().rposition(|b| b.depth <= group.depth)?;
        if self.blocks[above].depth < group.depth {
            return None;
        }
        self.swap(above, group.first, group.last, selection, false)
    }

    fn move_down(&self, selection: Selection) -> Option<Change> {
        let group = self.group(selection);
        let below = group.last + 1;
        if self.blocks.get(below)?.depth != group.depth {
            return None;
        }
        self.swap(group.first, below, self.subtree_end(below, group.depth), selection, true)
    }

    /// 이웃한 Block 묶음 `a..b`와 `b..=last`의 자리를 바꾼다. 선택은 `down`이면 앞
    /// 묶음에, 아니면 뒤 묶음에 있다. 선택이 없는 쪽을 옮겨 커서가 제자리에 남게 한다.
    fn swap(&self, a: usize, b: usize, last: usize, selection: Selection, down: bool) -> Option<Change> {
        // 선택이 깊은 Block에서 시작해 얕은 Block까지 걸치면 앞쪽이 부모를 잃는다.
        if self.blocks[a].depth != self.blocks[b].depth {
            return None;
        }
        let (a_first, a_last) = self.lines_of(a, b - 1);
        let (b_first, b_last) = self.lines_of(b, last);
        let (a_len, b_len) = (a_last - a_first + 1, b_last - b_first + 1);
        let top = Position { line: a_first, column: 0 };
        let (edits, selection) = if down {
            let moved = self.lines[b_first..=b_last].join("\n");
            (
                vec![
                    Edit { start: top, end: top, text: format!("{moved}\n") },
                    Edit { start: self.end_of(a_last), end: self.end_of(b_last), text: String::new() },
                ],
                selection.map(|p| Position { line: p.line + b_len, ..p }),
            )
        } else {
            let moved = self.lines[a_first..=a_last].join("\n");
            let bottom = self.end_of(b_last);
            (
                vec![
                    Edit { start: top, end: Position { line: b_first, column: 0 }, text: String::new() },
                    Edit { start: bottom, end: bottom, text: format!("\n{moved}") },
                ],
                selection.map(|p| Position { line: p.line - a_len, ..p }),
            )
        };
        let order = (0..a).chain(b..=last).chain(a..b).chain(last + 1..self.blocks.len()).collect();
        Some(Change { edits, selection, order: Some(order) })
    }
}

#[cfg(test)]
mod tests {
    use super::Command::*;
    use super::*;
    use crate::outline::Outline;

    /// 커서(`|`)나 선택(`«`에서 `|`까지)이 표시된 텍스트.
    fn marked(text: &str) -> (String, Selection) {
        let find = |mark: char| {
            text.split('\n').enumerate().find_map(|(line, l)| {
                let before = &l[..l.find(mark)?];
                Some(Position { line, column: utf16(&before.replace(['|', '«'], "")) })
            })
        };
        let head = find('|').unwrap();
        (text.replace(['|', '«'], ""), Selection { anchor: find('«').unwrap_or(head), head })
    }

    #[track_caller]
    fn check(command: Command, before: &str, after: &str) {
        let (text, selection) = marked(before);
        let change = run(command, &text, selection, &[]).expect("바뀌어야 한다");
        assert_eq!((apply(&text, &change.edits), change.selection), marked(after));
    }

    #[test]
    fn new_block_after_folded_children() {
        let check = |before: &str, after: &str| {
            let (text, selection) = marked(before);
            let change = run(NewBlock, &text, selection, &[0]).unwrap();
            assert_eq!((apply(&text, &change.edits), change.selection), marked(after));
        };
        check("- 가|\n  - 자식\n- 나", "- 가\n  - 자식\n- |\n- 나");
        check("- 가|나\n  둘째\n  - 자식", "- 가\n  - 자식\n- |나\n  둘째");
        check("|- 가\n  - 자식", "- \n|- 가\n  - 자식");
    }

    #[track_caller]
    fn nothing(command: Command, before: &str) {
        let (text, selection) = marked(before);
        assert_eq!(run(command, &text, selection, &[]), None);
    }

    #[test]
    fn new_block() {
        check(NewBlock, "  - 가|나", "  - 가\n  - |나");
        check(NewBlock, "- 가«나다|라", "- 가\n- |라");
        check(NewBlock, "- 가\n  둘|째", "- 가\n  둘\n- |째");
        check(NewBlock, "제목|", "제목\n- |");
    }

    #[test]
    fn new_block_before_the_text() {
        check(NewBlock, "|- 가", "- \n|- 가");
        check(NewBlock, "  -| 가", "  - \n  -| 가");
        check(NewBlock, "  - |가", "  - \n  - |가");
        check(NewBlock, "- 가\n  |둘째", "- 가\n- |둘째");
        check(NewBlock, "- 가\n|", "- 가\n- |");
    }

    #[test]
    fn line_break() {
        check(LineBreak, "  - 가|나", "  - 가\n    |나");
        check(LineBreak, "- 가\n  둘|", "- 가\n  둘\n  |");
        check(LineBreak, "|- 가", "- \n  |가");
    }

    #[test]
    fn indent_takes_children_and_lines() {
        check(
            Indent,
            "- 가\n- 나|\n  둘째 줄\n  - 다\n- 라",
            "- 가\n  - 나|\n    둘째 줄\n    - 다\n- 라",
        );
        check(Indent, "- 가\n- «나\n- 다|\n- 라", "- 가\n  - «나\n  - 다|\n- 라");
        nothing(Indent, "- 가|\n- 나");
        nothing(Indent, "- 가\n  - 나|");
    }

    #[test]
    fn outdent_takes_children_and_lines() {
        check(Outdent, "- 가\n  - 나|\n    둘째\n    - 다", "- 가\n- 나|\n  둘째\n  - 다");
        check(Outdent, "- 가\n |   - 나", "- 가\n|  - 나");
        nothing(Outdent, "- 가|\n  - 나");
    }

    #[test]
    fn move_takes_children() {
        check(MoveUp, "- 가\n  - 나\n- 다|\n  - 라\n- 마", "- 다|\n  - 라\n- 가\n  - 나\n- 마");
        check(MoveDown, "- 가|\n  - 나\n- 다\n  둘째\n  - 라", "- 다\n  둘째\n  - 라\n- 가|\n  - 나");
        check(MoveDown, "|- 가\n- 나", "- 나\n|- 가");
        check(MoveUp, "- 가\n- «나\n- 다|", "- «나\n- 다|\n- 가");
    }

    #[test]
    fn move_stays_among_siblings() {
        nothing(MoveUp, "- 가|\n- 나");
        nothing(MoveUp, "- 가\n  - 나|");
        nothing(MoveDown, "- 가\n  - 나|\n- 다");
        nothing(MoveDown, "- 가\n- 나|");
        nothing(MoveDown, "- 가\n  - «나\n- 다|\n- 라");
    }

    #[test]
    fn ids_follow_blocks_with_the_same_text() {
        let steps = [MoveDown, Indent, MoveUp, Outdent, MoveUp];
        let (mut text, mut selection) = marked("- 같음|\n  - 자식\n- 같음\n  - 자식\n- 같음");
        let mut outline = Outline::default();
        outline.update(&text);
        let id = outline.blocks()[0].id.clone();
        let mut all: Vec<String> = outline.blocks().iter().map(|b| b.id.clone()).collect();
        all.sort();
        let mut ran = 0;
        for step in steps {
            let Some(change) = run(step, &text, selection, &[]) else { continue };
            text = apply(&text, &change.edits);
            selection = change.selection;
            outline.rearrange(&text, &change.order.unwrap());
            let at = parse(&text).iter().position(|b| b.first == selection.head.line).unwrap();
            assert_eq!(outline.blocks()[at].id, id, "{step:?}");
            let mut ids: Vec<String> = outline.blocks().iter().map(|b| b.id.clone()).collect();
            ids.sort();
            assert_eq!(ids, all);
            ran += 1;
        }
        assert!(ran >= 4);
    }

    #[test]
    fn columns_are_utf16() {
        check(NewBlock, "- 😀|가", "- 😀\n- |가");
        check(MoveUp, "- 가\n- 😀|", "- 😀|\n- 가");
    }

    fn lone(line: usize, column: usize) -> Option<RawNewline> {
        Some(RawNewline::Lone { at: Position { line, column } })
    }

    #[test]
    fn a_newline_from_the_editor_is_found() {
        assert_eq!(raw_newline("- 한글", "- 한글\n"), lone(0, 4));
        assert_eq!(raw_newline("- 가\n- 나", "- 가\n\n- 나"), lone(0, 3));
        assert_eq!(raw_newline("- 가나", "- 가\n나"), lone(0, 3));
        assert_eq!(raw_newline("- ", "- 한\n"), Some(RawNewline::WithText { line: 1 }));
    }

    #[test]
    fn other_edits_are_not_a_newline() {
        assert_eq!(raw_newline("- 가", "- 가\n- "), None);
        assert_eq!(raw_newline("- 가", "- 가나"), None);
        assert_eq!(raw_newline("- 가\n- 나", "- 가"), None);
        assert_eq!(raw_newline("- 가", "- 가\n나\n"), None);
        // 실행 취소로 돌아온 줄.
        assert_eq!(raw_newline("- 가", "- \n- 가"), None);
        assert_eq!(raw_newline("- 가\n  나", "- 가\n  \n  나"), None);
    }
}
