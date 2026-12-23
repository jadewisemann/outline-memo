//! Block 구조를 바꾸는 명령. 편집기에 한 번에 넣을 수정과 그 뒤의 선택을 계산한다.
//! 열은 편집기와 같이 UTF-16 단위다.

use crate::{
    outline::{BULLET, INDENT, Parsed, bullet, indent_of, parse},
    syntax,
};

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
    pub fn caret(line: usize, column: usize) -> Self {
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
    pub selections: Vec<Selection>,
    /// 어느 Block이 어디로 갔는지 알면, 새로 놓인 순서대로 원래 몇 번째 Block이었는지.
    /// 새로 들어온 Block은 `None`이다.
    pub order: Option<Vec<Option<usize>>>,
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
    /// 선택이 닿은 Block을 자식과 함께 지운다.
    Delete,
    /// 맨 앞에 있는 커서의 줄을 앞줄에 잇는다.
    Join,
}

/// 텍스트 안에 들도록 옮긴 선택. 편집기의 선택은 텍스트보다 늦게 알려질 수 있다.
pub fn clamp(text: &str, selections: &[Selection]) -> Vec<Selection> {
    let lines: Vec<&str> = text.split('\n').collect();
    let inside = |p: Position| {
        let line = p.line.min(lines.len() - 1);
        Position { line, column: p.column.min(utf16(lines[line])) }
    };
    selections.iter().map(|s| s.map(inside)).collect()
}

/// 커서 하나가 내용의 맨 앞에 있는지. 여기서 지우면 `- `가 지워진다.
pub fn at_start(text: &str, selections: &[Selection]) -> bool {
    let page = Page::new(text, &[]);
    matches!(selections, [s] if s.anchor == s.head && s.head.column <= page.text_column(s.head.line))
}

/// `text`의 `selections`에서 `command`를 실행한다. 할 일이 없으면 `None`.
/// `folded`는 자식을 접어 둔 Block의 번호다.
pub fn run(command: Command, text: &str, selections: &[Selection], folded: &[usize]) -> Option<Change> {
    let page = Page::new(text, folded);
    match (command, selections) {
        (Command::Join, _) if !at_start(text, selections) => None,
        (Command::Join, _) => page.join(selections[0].head.line),
        (Command::Delete, _) => Some(page.delete(&page.groups(selections, false))),
        (Command::NewBlock | Command::LineBreak, [one]) => Some(page.split_at(command, *one)),
        (Command::NewBlock | Command::LineBreak, _) => Some(split_each(command, text, selections, folded)),
        (_, [one]) => page.restructure(command, *one),
        _ => restructure_each(command, text, selections, folded),
    }
}

/// 여러 곳에서 줄을 나눈다. 아래에서부터 나누면 위쪽의 자리가 바뀌지 않는다.
fn split_each(command: Command, text: &str, selections: &[Selection], folded: &[usize]) -> Change {
    let mut order: Vec<usize> = (0..selections.len()).collect();
    order.sort_by_key(|n| std::cmp::Reverse(selections[*n].range().0));
    let mut out = selections.to_vec();
    let mut now = text.to_owned();
    let mut below: Vec<usize> = Vec::new();
    for n in order {
        let change = Page::new(&now, folded).split_at(command, selections[n]);
        let next = apply(&now, &change.edits);
        let lines = |t: &str| t.matches('\n').count();
        for m in &below {
            out[*m] = out[*m].map(|p| Position { line: p.line + lines(&next) - lines(&now), ..p });
        }
        out[n] = change.selections[0];
        below.push(n);
        now = next;
    }
    Change { edits: vec![difference(text, &now)], selections: out, order: None }
}

/// 떨어진 여러 묶음을 하나씩 옮긴다. 옮기는 쪽에 가까운 묶음부터 옮겨야 서로 막지 않는다.
fn restructure_each(
    command: Command,
    text: &str,
    selections: &[Selection],
    folded: &[usize],
) -> Option<Change> {
    let page = Page::new(text, folded);
    let mut groups = page.groups(selections, matches!(command, Command::MoveUp | Command::MoveDown));
    if command == Command::MoveDown {
        groups.reverse();
    }
    let mut now = text.to_owned();
    let mut order: Vec<usize> = (0..page.blocks.len()).collect();
    for group in groups {
        let at = |old: usize| order.iter().position(|o| *o == old);
        let (Some(first), Some(last)) = (at(group.first), at(group.last)) else { continue };
        let page = Page::new(&now, &[]);
        let (first, last) = page.lines_of(first, last);
        let whole = Selection { anchor: Position { line: first, column: 0 }, head: page.end_of(last) };
        let Some(change) = page.restructure(command, whole) else { continue };
        let moved = change.order.unwrap_or_default();
        order = moved.into_iter().flatten().map(|o| order[o]).collect();
        now = apply(&now, &change.edits);
    }
    if now == text {
        return None;
    }
    let next = Page::new(&now, &[]);
    let mut to = vec![0; order.len()];
    for (new, old) in order.iter().enumerate() {
        to[*old] = new;
    }
    // 커서는 있던 Block의 같은 줄, 같은 글자를 따라간다.
    let follow = |p: Position| {
        let old = page.block_at(p.line);
        let line = next.blocks[to[old]].first + (p.line - page.blocks[old].first);
        let column = next.text_column(line) + p.column.saturating_sub(page.text_column(p.line));
        Position { line, column }
    };
    Some(Change {
        edits: vec![difference(text, &now)],
        selections: selections.iter().map(|s| s.map(follow)).collect(),
        order: Some(order.into_iter().map(Some).collect()),
    })
}

/// `line`에서 글자가 시작하는 자리.
pub fn text_start(text: &str, line: usize) -> Position {
    Position { line, column: Page::new(text, &[]).text_column(line) }
}

/// `prev`를 `next`로 바꾸는 가장 짧은 수정 하나.
fn difference(prev: &str, next: &str) -> Edit {
    let same = |(a, b): &(char, char)| a == b;
    let head: usize = prev.chars().zip(next.chars()).take_while(same).map(|(c, _)| c.len_utf8()).sum();
    let (old, new) = (&prev[head..], &next[head..]);
    let tail: usize =
        old.chars().rev().zip(new.chars().rev()).take_while(same).map(|(c, _)| c.len_utf8()).sum();
    Edit {
        start: position(prev, head),
        end: position(prev, prev.len() - tail),
        text: new[..new.len() - tail].to_owned(),
    }
}

fn position(text: &str, offset: usize) -> Position {
    let before = &text[..offset];
    let start = before.rfind('\n').map_or(0, |n| n + 1);
    Position { line: before.matches('\n').count(), column: utf16(&before[start..]) }
}

/// 선택한 글자마다 앞뒤에 `mark`를 붙인다. 이미 감싸고 있으면 떼어 낸다.
pub fn wrap(text: &str, selections: &[Selection], mark: &str) -> Change {
    let page = Page::new(text, &[]);
    let width = utf16(mark);
    let mut sorted: Vec<usize> = (0..selections.len()).collect();
    sorted.sort_by_key(|n| selections[*n].range());
    let mut edits = Vec::new();
    let mut out = selections.to_vec();
    let mut moved = (usize::MAX, 0isize); // 줄과, 그 줄에서 지금까지 밀린 칸
    for n in sorted {
        let (start, end) = selections[n].range();
        let (first, last) = (page.lines[start.line], page.lines[end.line]);
        let before = &first[..byte_column(first, start.column)];
        let after = &last[byte_column(last, end.column)..];
        // 앞의 선택을 풀면서 지운 기호는 이 선택의 것이 아니다.
        let used = edits.last().is_some_and(|e: &Edit| e.end.line == start.line && e.end.column + width > start.column);
        let wrapped = start != end && !used && before.ends_with(mark) && after.starts_with(mark);
        let mut edit = |start, end, text: &str| edits.push(Edit { start, end, text: text.to_owned() });
        let step = if wrapped {
            edit(Position { column: start.column - width, ..start }, start, "");
            edit(end, Position { column: end.column + width, ..end }, "");
            -(width as isize)
        } else if start == end {
            edit(start, start, &mark.repeat(2));
            width as isize
        } else {
            edit(start, start, mark);
            edit(end, end, mark);
            width as isize
        };
        if moved.0 != start.line {
            moved = (start.line, 0);
        }
        let shift = moved.1 + step;
        out[n] = selections[n].map(|p| Position {
            line: p.line,
            column: if p.line == start.line { p.column.saturating_add_signed(shift) } else { p.column },
        });
        moved = (end.line, if end.line == start.line { shift + step } else { step });
    }
    Change { edits, selections: out, order: Some((0..page.blocks.len()).map(Some).collect()) }
}

/// 고른 Block의 완료 상태를 함께 바꾼다. 체크박스가 없는 Block이 있으면 그것에만 붙인다.
pub fn toggle_task(text: &str, selections: &[Selection]) -> Change {
    let page = Page::new(text, &[]);
    let mut blocks: Vec<usize> = selections
        .iter()
        .flat_map(|s| {
            let (start, end) = s.range();
            page.block_at(start.line)..=page.block_at(end.line)
        })
        .collect();
    blocks.sort_unstable();
    blocks.dedup();
    let state = |block: &usize| {
        let line = page.blocks[*block].first;
        syntax::task(&page.lines[line][page.text_column(line)..])
    };
    let bare = blocks.iter().any(|b| state(b).is_none());
    let done = blocks.iter().all(|b| state(b) == Some(true));
    let mut edits = Vec::new();
    let mut added = Vec::new(); // 글이 뒤로 밀린 줄과 그 자리
    for block in blocks {
        let line = page.blocks[block].first;
        let at = page.text_column(line);
        let mut edit = |start: usize, end: usize, text: &str| {
            edits.push(Edit { start: Position { line, column: at + start }, end: Position { line, column: at + end }, text: text.to_owned() });
        };
        if !bare {
            edit(1, 2, if done { " " } else { "x" });
        } else if state(&block).is_none() {
            edit(0, 0, "[ ] ");
            added.push((line, at));
        }
    }
    let shift = |p: Position| match added.iter().find(|(line, at)| *line == p.line && *at <= p.column) {
        Some(_) => Position { column: p.column + syntax::TASK, ..p },
        None => p,
    };
    let selections = selections.iter().map(|s| s.map(shift)).collect();
    Change { edits, selections, order: Some((0..page.blocks.len()).map(Some).collect()) }
}

/// Block Selection의 한 묶음. 늘리는 동안 움직이지 않는 쪽과 움직이는 쪽의 Block이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub anchor: usize,
    pub head: usize,
}

/// 선택이 하나라도 Block 경계를 넘으면 모든 선택을 Block 단위로 바꾼다.
pub fn pick(text: &str, selections: &[Selection]) -> Option<Vec<Pick>> {
    let page = Page::new(text, &[]);
    let ends = |s: &Selection| {
        let (start, end) = s.range();
        // 줄 맨 앞까지 고른 것은 그 앞줄까지 고른 것이다.
        let last = if end.column == 0 && end.line > start.line { end.line - 1 } else { end.line };
        (page.block_at(start.line), page.block_at(last), s.head < s.anchor)
    };
    let crosses = |s: &Selection| s.anchor.line != s.head.line && page.block_at(s.anchor.line) != page.block_at(s.head.line);
    selections.iter().any(crosses).then(|| {
        let picks = selections.iter().map(|s| match ends(s) {
            (first, last, true) => Pick { anchor: last, head: first },
            (first, last, false) => Pick { anchor: first, head: last },
        });
        merge(&page, picks.collect())
    })
}

/// Block Selection을 한 Block씩 늘리거나 줄인다.
pub fn extend(text: &str, picks: &[Pick], down: bool, folded: &[usize]) -> Vec<Pick> {
    let page = Page::new(text, folded);
    let visible = page.visible();
    let picks = picks.iter().map(|pick| {
        let before = page.span(*pick);
        let mut at = visible.partition_point(|b| *b < pick.head);
        loop {
            let next = if down { at + 1 } else { at.wrapping_sub(1) };
            let Some(head) = visible.get(next) else { return *pick };
            let pick = Pick { head: *head, ..*pick };
            if page.span(pick) != before {
                return pick;
            }
            at = next;
        }
    });
    merge(&page, picks.collect())
}

/// 겹친 묶음을 합친다.
fn merge(page: &Page, mut picks: Vec<Pick>) -> Vec<Pick> {
    picks.sort_by_key(|p| page.span(*p));
    let mut out: Vec<Pick> = Vec::new();
    for pick in picks {
        let (first, last) = page.span(pick);
        match out.last_mut() {
            Some(prev) if page.span(*prev).1 >= first => {
                let (start, end) = (page.span(*prev).0, page.span(*prev).1.max(last));
                *prev = if prev.head < prev.anchor {
                    Pick { anchor: end, head: start }
                } else {
                    Pick { anchor: start, head: end }
                };
            }
            _ => out.push(pick),
        }
    }
    out
}

/// `picks`를 나타내는 편집기의 선택. 첫 줄의 `- `는 넣지 않아서, 글자를 입력해도 Block으로 남는다.
pub fn picked(text: &str, picks: &[Pick]) -> Vec<Selection> {
    let page = Page::new(text, &[]);
    let select = |pick: &Pick| {
        let (first, last) = page.span(*pick);
        let line = page.blocks[first].first;
        let start = Position { line, column: page.text_column(line) };
        let end = page.end_of(page.blocks[last].last);
        if pick.head < pick.anchor {
            Selection { anchor: end, head: start }
        } else {
            Selection { anchor: start, head: end }
        }
    };
    picks.iter().map(select).collect()
}

/// `picks`가 차지하는 줄의 첫 줄과 마지막 줄.
pub fn picked_lines(text: &str, picks: &[Pick]) -> Vec<(usize, usize)> {
    let page = Page::new(text, &[]);
    picks.iter().map(|p| page.span(*p)).map(|(first, last)| page.lines_of(first, last)).collect()
}

/// `picks`가 고른 Block의 수.
pub fn picked_count(text: &str, picks: &[Pick]) -> usize {
    let page = Page::new(text, &[]);
    picks.iter().map(|p| page.span(*p)).map(|(first, last)| last - first + 1).sum()
}

/// 선택이 닿은 Block을 자식과 함께, 가장 얕은 것이 맨 앞에 오게 내어쓴 텍스트.
pub fn copy(text: &str, selections: &[Selection]) -> String {
    let page = Page::new(text, &[]);
    let groups = page.groups(selections, false);
    let lines = groups.iter().flat_map(|g| {
        let (first, last) = page.lines_of(g.first, g.last);
        page.lines[first..=last].iter().map(|l| &l[indent_of(l).min(g.depth * INDENT)..])
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// `pasted`를 붙인다. 줄이 하나이고 Block이 아니면 편집기에 맡긴다(`None`).
///
/// Block이면 지금 Block 다음에 같은 깊이로 놓고, `replace`면 선택이 닿은 Block을 대신한다.
/// Block이 아닌 여러 줄은 지금 Block의 이어지는 줄이 된다.
pub fn paste(text: &str, selections: &[Selection], pasted: &str, replace: bool) -> Option<Change> {
    let pasted = pasted.replace("\r\n", "\n").replace('\t', "  ");
    let pasted = pasted.trim_end_matches('\n');
    let selection = selections.last()?;
    let page = Page::new(text, &[]);
    if bullet(pasted.split('\n').next()?).is_none() {
        if !pasted.contains('\n') || replace {
            return None;
        }
        let (start, end) = selection.range();
        let start = Position { column: start.column.max(page.text_column(start.line)), ..start };
        let depth = page.blocks[page.block_at(start.line)].depth;
        let inserted = pasted.replace('\n', &format!("\n{}", " ".repeat((depth + 1) * INDENT)));
        let last = inserted.rsplit('\n').next()?;
        return Some(Change {
            selections: vec![Selection::caret(start.line + pasted.matches('\n').count(), utf16(last))],
            edits: vec![Edit { start, end: end.max(start), text: inserted }],
            order: None,
        });
    }

    let base = pasted.split('\n').filter(|l| bullet(l).is_some()).map(indent_of).min()?;
    let groups = page.groups(if replace { selections } else { std::slice::from_ref(selection) }, false);
    let group = groups[0];
    let block = &page.blocks[group.first];
    let empty = group.first == group.last && block.text.is_empty();
    let shift = " ".repeat(group.depth * INDENT);
    let lines: Vec<String> =
        pasted.split('\n').map(|l| format!("{shift}{}", &l[indent_of(l).min(base)..])).collect();
    let count = parse(&lines.join("\n")).len();

    let kept: Vec<usize> = if replace || empty {
        (0..page.blocks.len()).filter(|b| !groups.iter().any(|g| (g.first..=g.last).contains(b))).collect()
    } else {
        (0..page.blocks.len()).collect()
    };
    let before = kept.iter().filter(|b| **b < group.first || !(replace || empty) && **b <= group.last).count();
    let rows = |blocks: &[usize]| -> Vec<String> {
        blocks
            .iter()
            .flat_map(|b| page.lines[page.blocks[*b].first..=page.blocks[*b].last].iter())
            .map(|l| (*l).to_owned())
            .collect()
    };
    let (above, below) = (rows(&kept[..before]), rows(&kept[before..]));
    let caret = above.len() + lines.len() - 1;
    let column = utf16(lines.last()?);
    let next = [above, lines, below].concat().join("\n");
    let mut order: Vec<Option<usize>> = kept.into_iter().map(Some).collect();
    order.splice(before..before, std::iter::repeat_n(None, count));
    Some(Change {
        edits: vec![difference(text, &next)],
        selections: vec![Selection::caret(caret, column)],
        order: Some(order),
    })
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

pub fn byte_column(line: &str, column: usize) -> usize {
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
#[derive(Debug, Clone, Copy)]
struct Group {
    first: usize,
    last: usize,
    /// 가장 얕은 깊이.
    depth: usize,
}

impl<'a> Page<'a> {
    fn new(text: &'a str, folded: &'a [usize]) -> Self {
        Page { lines: text.split('\n').collect(), blocks: parse(text), folded }
    }

    fn split_at(&self, command: Command, selection: Selection) -> Change {
        match command {
            Command::LineBreak => self.line_break(selection),
            _ => self.new_block(selection),
        }
    }

    fn restructure(&self, command: Command, selection: Selection) -> Option<Change> {
        match command {
            Command::Indent => self.indent(selection),
            Command::Outdent => self.outdent(selection),
            Command::MoveUp => self.move_up(selection),
            Command::MoveDown => self.move_down(selection),
            _ => None,
        }
    }

    /// 선택마다 함께 움직일 Block들. 겹치면 합치고, `adjacent`면 붙어 있는 형제도 합친다.
    fn groups(&self, selections: &[Selection], adjacent: bool) -> Vec<Group> {
        let mut groups: Vec<Group> = selections.iter().map(|s| self.group(*s)).collect();
        groups.sort_by_key(|g| (g.first, g.last));
        let mut out: Vec<Group> = Vec::new();
        for g in groups {
            match out.last_mut() {
                Some(p) if g.first <= p.last || adjacent && g.first == p.last + 1 && g.depth == p.depth => {
                    p.last = p.last.max(g.last);
                    p.depth = p.depth.min(g.depth);
                }
                _ => out.push(g),
            }
        }
        out
    }

    /// 접혀서 숨지 않은 Block들.
    fn visible(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut n = 0;
        while n < self.blocks.len() {
            out.push(n);
            n = if self.folded.contains(&n) { self.subtree_end(n, self.blocks[n].depth) } else { n } + 1;
        }
        out
    }

    /// `pick`이 고른 첫 Block과 마지막 Block. 고른 Block의 자식까지 넣는다.
    fn span(&self, pick: Pick) -> (usize, usize) {
        let (first, touched) = (pick.anchor.min(pick.head), pick.anchor.max(pick.head));
        let depth = self.blocks[first..=touched].iter().map(|b| b.depth).min().unwrap_or(0);
        (first, self.subtree_end(touched, depth))
    }

    /// `line`을 앞줄에 잇는다. 새 Block의 첫 줄이면 앞 Block과 합치고, 자식은 제 깊이에 남는다.
    fn join(&self, line: usize) -> Option<Change> {
        let start = self.end_of(line.checked_sub(1)?);
        let end = Position { line, column: self.text_column(line) };
        let mut order: Vec<Option<usize>> = (0..self.blocks.len()).map(Some).collect();
        let block = self.block_at(line);
        if self.blocks[block].first == line {
            // 앞 Block이 비어 있었으면 내용이 있던 쪽이 남는다.
            let gone = if self.blocks[block - 1].text.is_empty() { block - 1 } else { block };
            order.remove(gone);
        }
        Some(Change {
            edits: vec![Edit { start, end, text: String::new() }],
            selections: vec![Selection::caret(start.line, start.column)],
            order: Some(order),
        })
    }

    fn delete(&self, groups: &[Group]) -> Change {
        let gone = |b: &usize| groups.iter().any(|g| (g.first..=g.last).contains(b));
        let kept: Vec<usize> = (0..self.blocks.len()).filter(|b| !gone(b)).collect();
        if kept.is_empty() {
            let end = self.end_of(self.lines.len() - 1);
            let start = Position { line: 0, column: 0 };
            return Change {
                edits: vec![Edit { start, end, text: BULLET.to_owned() }],
                selections: vec![Selection::caret(0, BULLET.len())],
                order: Some(vec![None]),
            };
        }
        let mut edits = Vec::new();
        for g in groups {
            let (first, last) = self.lines_of(g.first, g.last);
            let (start, end) = match first.checked_sub(1) {
                Some(above) => (self.end_of(above), self.end_of(last)),
                None => (Position { line: 0, column: 0 }, Position { line: last + 1, column: 0 }),
            };
            edits.push(Edit { start, end, text: String::new() });
        }
        // 커서는 바로 위에 보이던 Block의 끝으로, 위가 없으면 남은 첫 Block의 앞으로 간다.
        let above = self.visible().into_iter().rfind(|b| *b < groups[0].first && kept.contains(b));
        let line = above.map_or(0, |b| self.blocks[b].last);
        let selection = match above {
            Some(_) => Selection::caret(line, self.end_of(line).column),
            None => Selection::caret(0, self.text_column(self.blocks[kept[0]].first)),
        };
        // 맨 앞 묶음을 지우면서 바로 다음 묶음의 앞 줄바꿈까지 지웠으면 겹치지 않게 한다.
        for n in 1..edits.len() {
            if edits[n].start < edits[n - 1].end {
                edits[n].start = edits[n - 1].end;
                edits[n].end = Position { line: edits[n].end.line + 1, column: 0 };
            }
        }
        Change { edits, selections: vec![selection], order: Some(kept.into_iter().map(Some).collect()) }
    }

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
                selections: vec![Selection::caret(line + 1, start.column)],
                order: None,
            };
        }
        if start == end && !on_bullet && line > 0 && start.column <= text_column {
            // 이어지는 줄의 맨 앞: 그 줄부터 새 Block이 된다.
            let selection = Selection::caret(line, prefix.len());
            return Change {
                edits: vec![Edit { start: at(0), end: at(text_column), text: prefix }],
                selections: vec![selection],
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
            selections: vec![Selection::caret(below.line - removed + 1, prefix.len())],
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
            selections: vec![Selection::caret(start.line + 1, prefix.len())],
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
        Change { edits, selections: vec![selection], order: Some((0..self.blocks.len()).map(Some).collect()) }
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
        let order = (0..a).chain(b..=last).chain(a..b).chain(last + 1..self.blocks.len()).map(Some).collect();
        Some(Change { edits, selections: vec![selection], order: Some(order) })
    }
}

#[cfg(test)]
mod tests {
    use super::Command::*;
    use super::*;
    use crate::outline::{Outline, Removed};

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
        let change = run(command, &text, &[selection], &[]).expect("바뀌어야 한다");
        assert_eq!((apply(&text, &change.edits), change.selections[0]), marked(after));
    }

    #[test]
    fn new_block_after_folded_children() {
        let check = |before: &str, after: &str| {
            let (text, selection) = marked(before);
            let change = run(NewBlock, &text, &[selection], &[0]).unwrap();
            assert_eq!((apply(&text, &change.edits), change.selections[0]), marked(after));
        };
        check("- 가|\n  - 자식\n- 나", "- 가\n  - 자식\n- |\n- 나");
        check("- 가|나\n  둘째\n  - 자식", "- 가\n  - 자식\n- |나\n  둘째");
        check("|- 가\n  - 자식", "- \n|- 가\n  - 자식");
    }

    #[track_caller]
    fn nothing(command: Command, before: &str) {
        let (text, selection) = marked(before);
        assert_eq!(run(command, &text, &[selection], &[]), None);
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
        outline.update(&text, &mut Removed::default());
        let id = outline.blocks()[0].id.clone();
        let mut all: Vec<String> = outline.blocks().iter().map(|b| b.id.clone()).collect();
        all.sort();
        let mut ran = 0;
        for step in steps {
            let Some(change) = run(step, &text, &[selection], &[]) else { continue };
            text = apply(&text, &change.edits);
            selection = change.selections[0];
            outline.rearrange(&text, &change.order.unwrap(), &mut Removed::default());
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

    /// `«`와 `|`로 표시한 선택 여러 개. 선택마다 둘 다 표시한다.
    fn many(text: &str) -> (String, Vec<Selection>) {
        let mut out = Vec::new();
        let mut open: Vec<(char, Position)> = Vec::new();
        for (line, l) in text.split('\n').enumerate() {
            let mut column = 0;
            for c in l.chars() {
                if !matches!(c, '|' | '«') {
                    column += c.len_utf16();
                    continue;
                }
                let at = Position { line, column };
                match open.pop() {
                    Some(('«', anchor)) => out.push(Selection { anchor, head: at }),
                    Some((_, head)) => out.push(Selection { anchor: at, head }),
                    None => open.push((c, at)),
                }
            }
        }
        (text.replace(['|', '«'], ""), out)
    }

    #[track_caller]
    fn check_many(command: Command, before: &str, after: &str) {
        let (text, selections) = many(before);
        let change = run(command, &text, &selections, &[]).expect("바뀌어야 한다");
        assert_eq!((apply(&text, &change.edits), change.selections), many(after));
    }

    #[test]
    fn every_caret_splits_its_block() {
        check_many(NewBlock, "- 가«|나\n  - 다«|라«|마", "- 가\n- «|나\n  - 다\n  - «|라\n  - «|마");
        check_many(LineBreak, "- 가«|나\n- 다«|", "- 가\n  «|나\n- 다\n  «|");
    }

    #[test]
    fn separate_groups_move_together() {
        check_many(Indent, "- 가\n- 나«|\n- 다\n- 라«|\n  - 마", "- 가\n  - 나«|\n- 다\n  - 라«|\n    - 마");
        check_many(MoveUp, "- 가\n- 나«|\n- 다\n- 라«|\n  - 마", "- 나«|\n- 가\n- 라«|\n  - 마\n- 다");
        check_many(MoveDown, "- 가«|\n- 나\n- 다«|\n- 라", "- 나\n- 가«|\n- 라\n- 다«|");
        // 맨 위에 붙어 있는 형제들은 서로 앞지르지 않는다.
        let (text, selections) = many("- 가«|\n- 나«|\n- 다");
        assert_eq!(run(MoveUp, &text, &selections, &[]), None);
    }

    #[test]
    fn delete_takes_whole_blocks() {
        check(Delete, "- 가\n- 나«나\n  - 다\n- 라|라\n  - 마\n- 바", "- 가|\n- 바");
        check(Delete, "- 가|\n  - 나\n- 다", "- |다");
        check(Delete, "- 가|\n  - 나", "- |");
        let (text, selections) = many("- 가«|\n- 나«|\n- 다\n- 라«|");
        let change = run(Delete, &text, &selections, &[]).unwrap();
        assert_eq!(apply(&text, &change.edits), "- 다");
        assert_eq!(change.order, Some(vec![Some(2)]));
    }

    #[test]
    fn a_line_joins_the_one_above() {
        check(Join, "- 가\n- |나\n  - 다", "- 가|나\n  - 다");
        check(Join, "- 가\n  |둘째\n- 나", "- 가|둘째\n- 나");
        check(Join, "- 가\n  - 나\n- |", "- 가\n  - 나|");
        nothing(Join, "- |가");
        nothing(Join, "- 가\n- 나|");
        let order = |text: &str| {
            let (text, selection) = marked(text);
            run(Join, &text, &[selection], &[]).unwrap().order.unwrap()
        };
        assert_eq!(order("- 가\n- |나"), [Some(0)]);
        assert_eq!(order("- \n- |나"), [Some(1)]);
    }

    #[test]
    fn marks_wrap_and_unwrap() {
        let check = |before: &str, after: &str| {
            let (text, selections) = many(before);
            let change = wrap(&text, &selections, "**");
            assert_eq!((apply(&text, &change.edits), change.selections), many(after));
        };
        check("- 가 «나|\n- «다|", "- 가 **«나|**\n- **«다|**");
        check("- 가 **«나|** «라|", "- 가 «나| **«라|**");
        check("- 가«|", "- 가**«|**");
    }

    #[test]
    fn a_mark_between_two_selections_is_removed_once() {
        let (text, selections) = many("- _«a|_«a|_");
        let change = wrap(&text, &selections, "_");
        // 앞의 것은 풀리고, 가운데 기호를 잃은 뒤의 것은 다시 감싼다.
        assert_eq!(apply(&text, &change.edits), "- a_a__");
        let columns: Vec<_> = change.selections.iter().map(|s| (s.anchor.column, s.head.column)).collect();
        assert_eq!(columns, [(2, 3), (4, 5)]);
    }

    #[test]
    fn tasks_change_together() {
        let toggled = |text: &str| {
            let (text, selections) = many(text);
            let change = toggle_task(&text, &selections);
            (apply(&text, &change.edits), change.selections[0].head.column)
        };
        assert_eq!(toggled("- 할|| 일"), ("- [ ] 할 일".to_owned(), 7));
        assert_eq!(toggled("- [ ] 할|| 일"), ("- [x] 할 일".to_owned(), 7));
        assert_eq!(toggled("- [x] 할|| 일"), ("- [ ] 할 일".to_owned(), 7));
        assert_eq!(toggled("- [x] 가||\n  - 나||").0, "- [x] 가\n  - [ ] 나");
        assert_eq!(toggled("- [x] 가||\n  - [ ] 나||").0, "- [x] 가\n  - [x] 나");
    }

    #[test]
    fn a_selection_over_a_border_becomes_blocks() {
        let picked_as = |before: &str| {
            let (text, selections) = many(before);
            pick(&text, &selections).map(|picks| picked(&text, &picks))
        };
        assert_eq!(picked_as("- 가«나\n  둘|째\n- 다"), None);
        assert_eq!(picked_as("- 가«나\n- 다|라\n  - 마"), Some(many("- «가나\n- 다라\n  - 마|").1));
        assert_eq!(picked_as("- 가|나\n- 다«라"), Some(many("- |가나\n- 다라«").1));
        // 하나만 넘어도 모두 바뀐다.
        assert_eq!(
            picked_as("- 가«나\n- 다|라\n- 마\n- 바«|사"),
            Some(many("- «가나\n- 다라|\n- 마\n- «바사|").1)
        );
    }

    #[test]
    fn blocks_are_picked_one_by_one() {
        let text = "- 가\n  - 나\n  - 다\n- 라\n- 마";
        let step = |pick: Pick, down, folded: &[usize]| extend(text, &[pick], down, folded)[0];
        let one = Pick { anchor: 1, head: 1 };
        let two = step(one, true, &[]);
        assert_eq!(two, Pick { anchor: 1, head: 2 });
        assert_eq!(step(two, false, &[]), one);
        assert_eq!(step(one, false, &[]), Pick { anchor: 1, head: 0 });
        // 자식까지 이미 골랐으므로 다음 형제로 넘어간다.
        assert_eq!(step(Pick { anchor: 0, head: 0 }, true, &[]), Pick { anchor: 0, head: 3 });
        // 접혀서 보이지 않는 자식은 건너뛴다.
        assert_eq!(step(Pick { anchor: 3, head: 3 }, false, &[0]), Pick { anchor: 3, head: 0 });
        assert_eq!(step(Pick { anchor: 4, head: 4 }, true, &[]), Pick { anchor: 4, head: 4 });
    }

    #[test]
    fn copied_blocks_paste_at_the_depth_of_the_caret() {
        let (text, selections) = marked("- 가\n  - 나«\n    - 다\n  - 라|");
        let copied = copy(&text, &[selections]);
        assert_eq!(copied, "- 나\n  - 다\n- 라");
        let check = |before: &str, pasted: &str, replace, after: &str| {
            let (text, selection) = marked(before);
            let change = paste(&text, &[selection], pasted, replace).expect("바뀌어야 한다");
            assert_eq!((apply(&text, &change.edits), change.selections[0]), marked(after));
        };
        check("- 가\n  - 마|\n- 바", &copied, false, "- 가\n  - 마\n  - 나\n    - 다\n  - 라|\n- 바");
        check("- 가\n  - |\n- 바", &copied, false, "- 가\n  - 나\n    - 다\n  - 라|\n- 바");
        check("- 가\n- «마\n- 바|", "    - 나", true, "- 가\n- 나|");
        check("  - 가|나", "하나\n둘", false, "  - 가하나\n    둘|나");
        assert_eq!(paste("- 가", &[Selection::caret(0, 3)], "한 줄", false), None);
    }
}
