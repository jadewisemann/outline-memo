//! 편집기 텍스트에서 서식이 있는 자리를 찾는다. 기호를 지우거나 바꾸지 않고, 어디가
//! 무엇인지만 알려 준다. 열은 편집기와 같이 UTF-16 단위다.

use std::{ops::Range, rc::Rc};

use crate::{
    command::{Position, byte_column},
    highlight::{self, Token, highlight},
    outline::{BULLET, INDENT, bullet, indent_of, parse},
};

/// 서식을 맡은 Plugin마다 하나씩 켜는 문법.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Markdown,
    PageLink,
    Task,
    CodeBlock,
    Link,
    BlockRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 서식을 만든 기호.
    Marker,
    /// 헤딩과 그 단계(1부터).
    Heading(u8),
    Bold,
    Italic,
    Strike,
    Code,
    PageLink,
    Link,
    BlockRef,
    /// 할 일의 체크박스.
    Checkbox,
    /// 끝낸 할 일의 글.
    Done,
    /// 코드 블록 안의 글.
    CodeBlock,
    Token(Token),
}

/// 줄 하나 안의 자리.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub kind: Kind,
    pub start: Position,
    pub end: Position,
}

/// `text`에서 `on`에 든 문법이 있는 자리. 글자 안의 서식은 `shown`에 든 줄에서만 찾는다.
fn spans(text: &str, on: &[Syntax], shown: &Range<usize>) -> Vec<Span> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    for block in parse(text) {
        let start = |line: usize| {
            let text = lines[line];
            match bullet(text) {
                Some(_) if line == block.first => (indent_of(text) + BULLET.len()).min(text.len()),
                _ => indent_of(text).min((block.depth + 1) * INDENT),
            }
        };
        // 열린 코드 블록이 시작한 줄과, 그 안에서 색을 입힐 자리.
        let mut fence: Option<(usize, Rc<highlight::Lines>)> = None;
        for (line, text) in lines.iter().enumerate().take(block.last + 1).skip(block.first) {
            let first = line == block.first;
            let from = start(line);
            let mut scan = Line { text, line, on, out: &mut out };
            if from > 0 && first && scan.has(Syntax::Markdown) {
                scan.put(Kind::Marker, from - BULLET.len().min(from), from);
            }
            let coded = scan.has(Syntax::CodeBlock) && shown.contains(&line);
            if let Some(language) = text[from..].strip_prefix("```") {
                fence = match fence {
                    Some(_) => None,
                    None if scan.has(Syntax::CodeBlock) && line <= shown.end && shown.start <= block.last => {
                        let body = (line + 1..=block.last).map(|line| &lines[line][start(line)..]);
                        let body: Vec<&str> = body.take_while(|text| !text.starts_with("```")).collect();
                        Some((line, highlight(language.trim(), &body)))
                    }
                    None => Some((line, Rc::default())),
                };
                if coded {
                    scan.put(Kind::Marker, from, text.len());
                }
            } else if let Some((opened, tokens)) = &fence {
                if coded {
                    scan.put(Kind::CodeBlock, from, text.len());
                    for (range, token) in tokens.get(line - opened - 1).into_iter().flatten() {
                        scan.put(Kind::Token(*token), from + range.start, from + range.end);
                    }
                }
            } else {
                let from = if first { scan.task(from) } else { from };
                let from = if first { scan.heading(from) } else { from };
                if shown.contains(&line) {
                    scan.inline(from, text.len());
                }
            }
        }
    }
    out
}

/// 겹치지 않게 자른 조각과, 그 조각에 걸린 종류들(바깥 것부터).
///
/// `shown`에 들지 않은 줄에서는 줄 높이를 바꾸는 것만 돌려준다. 그 줄까지 모두 꾸미면
/// 큰 Page에서 입력이 느려지고, 높이를 빠뜨리면 스크롤할 때 화면이 튄다.
pub fn pieces(text: &str, on: &[Syntax], shown: Range<usize>) -> Vec<(Position, Position, Vec<Kind>)> {
    let mut out = Vec::new();
    for spans in spans(text, on, &shown).chunk_by(|a, b| a.start.line == b.start.line) {
        if !shown.contains(&spans[0].start.line) {
            let tall = spans.iter().filter(|s| matches!(s.kind, Kind::Heading(_)));
            out.extend(tall.map(|s| (s.start, s.end, vec![s.kind])));
            continue;
        }
        let mut cuts: Vec<Position> = spans.iter().flat_map(|s| [s.start, s.end]).collect();
        cuts.sort();
        cuts.dedup();
        for cut in cuts.windows(2) {
            let over = spans.iter().filter(|s| s.start <= cut[0] && cut[1] <= s.end);
            let kinds: Vec<Kind> = over.map(|s| s.kind).collect();
            if !kinds.is_empty() {
                out.push((cut[0], cut[1], kinds));
            }
        }
    }
    out
}

/// 짝을 이루는 강조 기호. 긴 것부터 찾는다.
const EMPHASIS: [(&str, &[Kind]); 6] = [
    ("***", &[Kind::Bold, Kind::Italic]),
    ("**", &[Kind::Bold]),
    ("__", &[Kind::Bold]),
    ("~~", &[Kind::Strike]),
    ("*", &[Kind::Italic]),
    ("_", &[Kind::Italic]),
];

struct Line<'a> {
    text: &'a str,
    line: usize,
    on: &'a [Syntax],
    out: &'a mut Vec<Span>,
}

impl Line<'_> {
    fn has(&self, syntax: Syntax) -> bool {
        self.on.contains(&syntax)
    }

    /// 바이트 범위 `from..to`를 `kind`로 표시한다.
    fn put(&mut self, kind: Kind, from: usize, to: usize) {
        let at = |byte: usize| Position { line: self.line, column: self.text[..byte].encode_utf16().count() };
        let (start, end) = (at(from), at(to));
        self.out.push(Span { kind, start, end });
    }

    /// `from`이 체크박스면 표시하고, 글이 시작하는 자리를 돌려준다.
    fn task(&mut self, from: usize) -> usize {
        let Some(done) = task(&self.text[from..]).filter(|_| self.has(Syntax::Task)) else { return from };
        let to = from + TASK;
        self.put(Kind::Checkbox, from, to - 1);
        if done {
            self.put(Kind::Done, to, self.text.len());
        }
        to
    }

    /// `from`이 헤딩의 시작이면 표시하고, 내용이 시작하는 자리를 돌려준다.
    fn heading(&mut self, from: usize) -> usize {
        let rest = &self.text[from..];
        let level = rest.bytes().take_while(|b| *b == b'#').count();
        if !self.has(Syntax::Markdown) || !(1..=6).contains(&level) || !rest[level..].starts_with(' ') {
            return from;
        }
        self.put(Kind::Heading(level as u8), from, self.text.len());
        self.put(Kind::Marker, from, from + level);
        from + level
    }

    fn inline(&mut self, mut at: usize, end: usize) {
        while at < end {
            let rest = &self.text[at..end];
            let found = self
                .code(at, rest)
                .or_else(|| self.page_link(at, rest))
                .or_else(|| self.link(at, rest))
                .or_else(|| self.block_ref(at, rest))
                .or_else(|| self.emphasis(at, rest));
            at += found.unwrap_or_else(|| {
                let escaped = usize::from(rest.starts_with('\\'));
                rest.chars().take(1 + escaped).map(char::len_utf8).sum()
            });
        }
    }

    /// 인라인 코드면 그 길이.
    fn code(&mut self, at: usize, rest: &str) -> Option<usize> {
        let ticks = rest.bytes().take_while(|b| *b == b'`').count();
        if ticks == 0 {
            return None;
        }
        let body = &rest[ticks..];
        let Some(close) = close_code(body, ticks) else { return Some(ticks) };
        let end = ticks + close + ticks;
        if self.has(Syntax::Markdown) {
            self.put(Kind::Code, at, at + end);
            self.put(Kind::Marker, at, at + ticks);
            self.put(Kind::Marker, at + end - ticks, at + end);
        }
        Some(end)
    }

    /// Page Link면 그 길이.
    fn page_link(&mut self, at: usize, rest: &str) -> Option<usize> {
        let end = page_link(rest).filter(|_| self.has(Syntax::PageLink))?;
        self.put(Kind::PageLink, at, at + end);
        self.put(Kind::Marker, at, at + 2);
        self.put(Kind::Marker, at + end - 2, at + end);
        Some(end)
    }

    /// 일반 링크면 그 길이.
    fn link(&mut self, at: usize, rest: &str) -> Option<usize> {
        let link = link(rest).filter(|_| self.has(Syntax::Link))?;
        self.put(Kind::Link, at, at + link.end);
        if link.text > 0 {
            self.put(Kind::Marker, at, at + 1);
            self.put(Kind::Marker, at + link.text, at + link.end);
        }
        Some(link.end)
    }

    /// Block 참조면 그 길이.
    fn block_ref(&mut self, at: usize, rest: &str) -> Option<usize> {
        let end = block_ref(rest).filter(|_| self.has(Syntax::BlockRef))?.len() + 4;
        self.put(Kind::BlockRef, at, at + end);
        self.put(Kind::Marker, at, at + 2);
        self.put(Kind::Marker, at + end - 2, at + end);
        Some(end)
    }

    /// 강조면 안쪽까지 표시하고 그 길이.
    fn emphasis(&mut self, at: usize, rest: &str) -> Option<usize> {
        if !self.has(Syntax::Markdown) {
            return None;
        }
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
        for (mark, kinds) in EMPHASIS {
            let Some(body) = rest.strip_prefix(mark) else { continue };
            // `snake_case`의 밑줄은 기울임이 아니다.
            if mark.starts_with('_') && word(self.text[..at].chars().next_back()) {
                continue;
            }
            let closes = |close: usize| {
                let after = body[close + mark.len()..].chars().next();
                !(mark.starts_with('_') && word(after))
            };
            let Some(close) = close_emphasis(body, mark, closes) else { continue };
            let (inner, end) = (at + mark.len(), at + mark.len() + close + mark.len());
            for kind in kinds {
                self.put(*kind, at, end);
            }
            self.put(Kind::Marker, at, inner);
            self.put(Kind::Marker, end - mark.len(), end);
            self.inline(inner, end - mark.len());
            return Some(end - at);
        }
        None
    }
}

/// `rest`가 `[[이름]]`으로 시작하면 그 길이.
fn page_link(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("[[")?;
    let name = &body[..body.find("]]")?];
    (!name.trim().is_empty() && !name.contains("[[")).then_some(name.len() + 4)
}

/// 체크박스와 뒤의 빈칸의 길이.
pub const TASK: usize = "[ ] ".len();

/// `text`가 체크박스로 시작하면, 끝낸 것인지.
pub fn task(text: &str) -> Option<bool> {
    match text.get(..TASK)? {
        "[ ] " => Some(false),
        "[x] " | "[X] " => Some(true),
        _ => None,
    }
}

struct Link<'a> {
    /// 닫는 `]`의 자리. 주소만 적은 링크면 0.
    text: usize,
    url: &'a str,
    end: usize,
}

/// `rest`가 `[글](주소)`나 `https://…`로 시작하면 그 링크.
fn link(rest: &str) -> Option<Link<'_>> {
    if let Some(body) = rest.strip_prefix('[') {
        let text = 1 + body.find(']')?;
        let url = rest[text + 1..].strip_prefix('(')?;
        let mut open = 0;
        let close = url.find(|c: char| match c {
            '(' => {
                open += 1;
                false
            }
            ')' if open == 0 => true,
            ')' => {
                open -= 1;
                false
            }
            c => c.is_whitespace(),
        })?;
        let fits = text > 1 && close > 0 && url[close..].starts_with(')');
        return fits.then(|| Link { text, url: &url[..close], end: text + 2 + close + 1 });
    }
    let scheme = ["https://", "http://"].into_iter().find(|s| rest.starts_with(s))?;
    // 주소에 바로 붙여 쓴 조사는 주소가 아니다.
    let url = &rest[..rest.find(|c: char| !c.is_ascii_graphic() || "<>\"`".contains(c)).unwrap_or(rest.len())];
    let mut url = url.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '~']);
    while url.ends_with(')') && url.matches(')').count() > url.matches('(').count() {
        url = &url[..url.len() - 1];
    }
    (url.len() > scheme.len()).then_some(Link { text: 0, url, end: url.len() })
}

/// `at`이 닿은 일반 링크의 주소.
pub fn link_at(text: &str, at: Position) -> Option<String> {
    let found = touched(text, Syntax::Link, Kind::Link, at)?;
    link(&found).map(|link| link.url.to_owned())
}

/// `rest`가 `((Block의 ID))`로 시작하면 그 ID.
fn block_ref(rest: &str) -> Option<&str> {
    let body = rest.strip_prefix("((")?;
    let id = &body[..body.find("))")?];
    uuid::Uuid::try_parse(id).is_ok().then_some(id)
}

/// `shown`에 든 줄의 Block 참조. 줄과 가리키는 Block의 ID다.
pub fn block_refs(text: &str, shown: Range<usize>) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let spans = spans(text, &[Syntax::BlockRef], &shown);
    let refs = spans.iter().filter(|s| s.kind == Kind::BlockRef);
    // ID에는 ASCII만 들지만 그 앞의 글은 아닐 수 있어서 칸을 바이트로 바꾼다.
    refs.filter_map(|s| {
        let line = lines[s.start.line];
        Some((s.start.line, block_ref(&line[byte_column(line, s.start.column)..])?.to_owned()))
    })
    .collect()
}

/// `at`이 닿은 Block 참조가 가리키는 ID.
pub fn block_ref_at(text: &str, at: Position) -> Option<String> {
    let found = touched(text, Syntax::BlockRef, Kind::BlockRef, at)?;
    block_ref(&found).map(str::to_owned)
}

/// `at`이 닿은 `kind`의 글.
fn touched(text: &str, syntax: Syntax, kind: Kind, at: Position) -> Option<String> {
    let line = text.split('\n').nth(at.line)?;
    let spans = spans(text, &[syntax], &(at.line..at.line + 1));
    let span = spans.iter().find(|s| {
        s.kind == kind && s.start.line == at.line && s.start.column <= at.column && at.column <= s.end.column
    })?;
    let line: Vec<u16> = line.encode_utf16().collect();
    String::from_utf16(&line[span.start.column..span.end.column]).ok()
}

/// Block의 글에서 Page Link의 이름이 있는 자리.
pub fn page_links(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut fence = false;
    for line in text.split('\n') {
        if line.starts_with("```") {
            fence = !fence;
        }
        let mut at = 0;
        while !fence && at < line.len() {
            let rest = &line[at..];
            let ticks = rest.bytes().take_while(|b| *b == b'`').count();
            at += if ticks > 0 {
                ticks + close_code(&rest[ticks..], ticks).map_or(0, |close| close + ticks)
            } else if let Some(len) = page_link(rest) {
                out.push(start + at + 2..start + at + len - 2);
                len
            } else {
                rest.chars().take(1 + usize::from(rest.starts_with('\\'))).map(char::len_utf8).sum()
            };
        }
        start += line.len() + 1;
    }
    out
}

/// `at`이 닿은 Page Link의 이름.
pub fn page_link_at(text: &str, at: Position) -> Option<String> {
    let found = touched(text, Syntax::PageLink, Kind::PageLink, at)?;
    Some(found[2..found.len() - 2].to_owned())
}

/// `body`에서 백틱 `ticks`개로 닫히는 자리.
fn close_code(body: &str, ticks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = body[at..].find('`') {
        let start = at + found;
        let run = body[start..].bytes().take_while(|b| *b == b'`').count();
        if run == ticks {
            return Some(start);
        }
        at = start + run;
    }
    None
}

/// `body`에서 `mark`가 닫히는 자리. 여는 기호 뒤와 닫는 기호 앞에는 빈칸이 없어야 한다.
fn close_emphasis(body: &str, mark: &str, closes: impl Fn(usize) -> bool) -> Option<usize> {
    if body.chars().next().is_none_or(char::is_whitespace) {
        return None;
    }
    let symbol = mark.chars().next()?;
    let mut at = 0;
    while at < body.len() {
        let rest = &body[at..];
        let ticks = rest.bytes().take_while(|b| *b == b'`').count();
        if ticks > 0 {
            at += ticks + close_code(&rest[ticks..], ticks).map_or(0, |close| close + ticks);
        } else if let Some(len) = page_link(rest).or_else(|| Some(link(rest)?.end)) {
            at += len;
        } else if rest.starts_with('\\') {
            at += rest.chars().take(2).map(char::len_utf8).sum::<usize>();
        } else if rest.starts_with(symbol) {
            let run = rest.chars().take_while(|c| *c == symbol).count();
            // 다른 길이의 기호는 안쪽의 다른 강조다. 함께 닫힐 때는 뒤쪽이 바깥 것이다.
            let close = at + run - mark.len().min(run);
            let fits = run == mark.len() || run == 3 && mark.len() < 3;
            let spaced = body[..at].chars().next_back().is_none_or(char::is_whitespace);
            if fits && !spaced && closes(close) {
                return Some(close);
            }
            at += run;
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 기호를 뺀 자리를 `(종류, 글자)`로.
    fn found(text: &str) -> Vec<(Kind, String)> {
        let slice = |s: &Span| {
            let line: Vec<u16> = text.split('\n').nth(s.start.line).unwrap().encode_utf16().collect();
            String::from_utf16(&line[s.start.column..s.end.column]).unwrap()
        };
        let spans = spans(text, &[Syntax::Markdown], &(0..usize::MAX));
        spans.iter().filter(|s| s.kind != Kind::Marker).map(|s| (s.kind, slice(s))).collect()
    }
    fn is(text: &str, expected: &[(Kind, &str)]) {
        let expected: Vec<_> = expected.iter().map(|(k, t)| (*k, (*t).to_owned())).collect();
        assert_eq!(found(text), expected, "{text}");
    }

    #[test]
    fn headings() {
        is("- # 제목", &[(Kind::Heading(1), "# 제목")]);
        is("  - ### 셋\n    # 아님", &[(Kind::Heading(3), "### 셋")]);
        is("- #태그", &[]);
        is("- ####### 일곱", &[]);
    }

    #[test]
    fn emphasis() {
        is("- 앞 **굵게**은 뒤", &[(Kind::Bold, "**굵게**")]);
        is("- _기울임_은 *이것*도", &[(Kind::Italic, "_기울임_"), (Kind::Italic, "*이것*")]);
        is("- ~~취소~~ `코드`", &[(Kind::Strike, "~~취소~~"), (Kind::Code, "`코드`")]);
        is("- **굵고 _기운_ 글**", &[(Kind::Bold, "**굵고 _기운_ 글**"), (Kind::Italic, "_기운_")]);
        is("- **굵고 *기운***", &[(Kind::Bold, "**굵고 *기운***"), (Kind::Italic, "*기운*")]);
        is("- ***둘***", &[(Kind::Bold, "***둘***"), (Kind::Italic, "***둘***")]);
        is("- 😀 **굵게**", &[(Kind::Bold, "**굵게**")]);
    }

    #[test]
    fn not_emphasis() {
        for text in ["- 2 * 3 * 4", "- snake_case_name", "- **열기만", "- ** 빈칸 **", "- \\*글\\*", "- ****"] {
            is(text, &[]);
        }
        is("- `**코드**`", &[(Kind::Code, "`**코드**`")]);
        is("- **a `**` b**", &[(Kind::Bold, "**a `**` b**"), (Kind::Code, "`**`")]);
        is("- 코드\n  ```\n  **그대로**\n  ```\n  **굵게**", &[(Kind::Bold, "**굵게**")]);
    }

    #[test]
    fn pieces_do_not_overlap() {
        let pieces: Vec<_> = pieces("- **가_나_**", &[Syntax::Markdown], 0..1)
            .into_iter()
            .map(|(start, end, kinds)| (start.column, end.column, kinds))
            .collect();
        let (bold, italic, marker) = (Kind::Bold, Kind::Italic, Kind::Marker);
        assert_eq!(
            pieces,
            [
                (0, 2, vec![marker]),
                (2, 4, vec![bold, marker]),
                (4, 5, vec![bold]),
                (5, 6, vec![bold, italic, marker]),
                (6, 7, vec![bold, italic]),
                (7, 8, vec![bold, italic, marker]),
                (8, 10, vec![bold, marker]),
            ]
        );
    }

    #[test]
    fn only_headings_are_found_out_of_sight() {
        let pieces = pieces("- **가**\n- # **나**\n- 다", &[Syntax::Markdown], 2..3);
        let kinds: Vec<_> = pieces.into_iter().map(|(start, _, kinds)| (start.line, kinds)).collect();
        assert_eq!(kinds, [(1, vec![Kind::Heading(1)]), (2, vec![Kind::Marker])]);
    }

    #[test]
    fn tasks_and_code_blocks() {
        let on = [Syntax::Markdown, Syntax::Task, Syntax::CodeBlock];
        let kinds = |text: &str| -> Vec<(usize, usize, Kind)> {
            spans(text, &on, &(0..99)).iter().map(|s| (s.start.line, s.start.column, s.kind)).collect()
        };
        assert_eq!(kinds("- [ ] 할 일"), [(0, 0, Kind::Marker), (0, 2, Kind::Checkbox)]);
        assert_eq!(kinds("- [x] 한 일"), [(0, 0, Kind::Marker), (0, 2, Kind::Checkbox), (0, 6, Kind::Done)]);
        assert_eq!(kinds("- [y] 글 [ ] "), [(0, 0, Kind::Marker)]);
        assert_eq!(
            kinds("- ```rs\n  let\n  ```\n  let"),
            [
                (0, 0, Kind::Marker),
                (0, 2, Kind::Marker),
                (1, 2, Kind::CodeBlock),
                (1, 2, Kind::Token(Token::Keyword)),
                (2, 2, Kind::Marker),
            ],
        );
    }

    #[test]
    fn links_have_addresses() {
        let text = "- [글](https://a.b/c_(d)) https://a.b/x_y_z을 (http://c.d). _https://e.f/g_h i_ `http://no.no` [a](b c)";
        let at = |part: &str| {
            let column = text[..text.find(part).unwrap()].encode_utf16().count();
            link_at(text, Position { line: 0, column })
        };
        assert_eq!(at("글").as_deref(), Some("https://a.b/c_(d)"));
        assert_eq!(at("x_y").as_deref(), Some("https://a.b/x_y_z"));
        assert_eq!(at("c.d").as_deref(), Some("http://c.d"));
        assert_eq!(at("g_h").as_deref(), Some("https://e.f/g_h"));
        assert_eq!(at("no.no"), None);
        assert_eq!(at("a](b"), None);
    }

    #[test]
    fn page_links_are_found_outside_code() {
        let text = "- [[가 나]] `[[코드]]` _[[a_b]]_\n  ```\n  [[블록]]\n  ```\n  \\[[아님]] [[]] [[다]]";
        let names = |text: &str| -> Vec<String> {
            page_links(text).into_iter().map(|r| text[r].to_owned()).collect()
        };
        let block = parse(text).remove(0).text;
        assert_eq!(names(&block), ["가 나", "a_b", "다"]);
        let at = |line, column| page_link_at(text, Position { line, column });
        assert_eq!(at(0, 2).as_deref(), Some("가 나"));
        assert_eq!(at(0, 9).as_deref(), Some("가 나"));
        assert_eq!(at(0, 10), None);
        assert_eq!(at(0, 13), None);
        assert_eq!(at(2, 5), None);
    }

    #[test]
    fn markers_keep_their_place() {
        let markers: Vec<_> = spans("  - # **가**", &[Syntax::Markdown], &(0..1))
            .into_iter()
            .filter(|s| s.kind == Kind::Marker)
            .map(|s| (s.start.column, s.end.column))
            .collect();
        assert_eq!(markers, [(2, 4), (4, 5), (6, 8), (9, 11)]);
        assert_eq!(spans("- # **가**", &[], &(0..1)), []);
    }
}
