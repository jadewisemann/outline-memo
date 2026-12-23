//! 코드 블록을 언어에 맞게 나눈다.

use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc, sync::LazyLock};

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Comment,
    String,
    Constant,
    Keyword,
    Function,
    Type,
}

/// 줄마다, 색을 입힐 바이트 범위.
pub type Lines = Vec<Vec<(Range<usize>, Token)>>;

/// 이보다 긴 코드는 고칠 때마다 다시 나누기에 느려서 색을 입히지 않는다.
const MAX_BYTES: usize = 50_000;
/// 기억해 두는 코드 블록의 수.
const CACHED: usize = 32;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// 범위 이름의 앞부분과 그 뜻. 먼저 맞는 것을 쓴다.
static SCOPES: LazyLock<Vec<(Scope, Token)>> = LazyLock::new(|| {
    [
        ("comment", Token::Comment),
        ("string", Token::String),
        ("constant.character", Token::String),
        ("constant", Token::Constant),
        ("keyword", Token::Keyword),
        ("storage", Token::Keyword),
        ("entity.name.function", Token::Function),
        ("support.function", Token::Function),
        ("variable.function", Token::Function),
        ("entity.name", Token::Type),
        ("support.type", Token::Type),
        ("support.class", Token::Type),
    ]
    .into_iter()
    .filter_map(|(name, token)| Some((Scope::new(name).ok()?, token)))
    .collect()
});

thread_local! {
    static CACHE: RefCell<HashMap<(String, String), Rc<Lines>>> = RefCell::default();
}

/// `code`를 `language`로 읽는다. 모르는 언어면 빈 결과다.
pub fn highlight(language: &str, code: &[&str]) -> Rc<Lines> {
    let key = (language.to_lowercase(), code.join("\n"));
    if key.0.is_empty() || key.1.len() > MAX_BYTES {
        return Rc::default();
    }
    if let Some(done) = CACHE.with_borrow(|cache| cache.get(&key).cloned()) {
        return done;
    }
    let lines = Rc::new(parse(&key.0, code).unwrap_or_default());
    CACHE.with_borrow_mut(|cache| {
        if cache.len() >= CACHED {
            cache.clear();
        }
        cache.insert(key, lines.clone());
    });
    lines
}

fn parse(language: &str, code: &[&str]) -> Option<Lines> {
    let mut state = ParseState::new(SYNTAXES.find_syntax_by_token(language)?);
    let mut stack = ScopeStack::new();
    let mut out = Vec::new();
    for line in code {
        let mut tokens: Vec<(Range<usize>, Token)> = Vec::new();
        let mut from = 0;
        let mut put = |range: Range<usize>, stack: &ScopeStack| {
            let Some(token) = token(stack).filter(|_| !range.is_empty()) else { return };
            match tokens.last_mut() {
                Some((last, same)) if last.end == range.start && *same == token => last.end = range.end,
                _ => tokens.push((range, token)),
            }
        };
        for (at, op) in state.parse_line(&format!("{line}\n"), &SYNTAXES).ok()? {
            let at = at.min(line.len());
            put(from..at, &stack);
            from = at;
            stack.apply(&op).ok()?;
        }
        put(from..line.len(), &stack);
        out.push(tokens);
    }
    Some(out)
}

/// 가장 안쪽 범위의 뜻.
fn token(stack: &ScopeStack) -> Option<Token> {
    stack.as_slice().iter().rev().find_map(|scope| {
        SCOPES.iter().find(|(prefix, _)| prefix.is_prefix_of(*scope)).map(|(_, token)| *token)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_split_by_its_language() {
        let code = ["// 설명", "fn main() {", "    let 값 = \"글\";", "}"];
        let lines = highlight("Rust", &code);
        let found: Vec<(&str, Token)> =
            code.iter().zip(lines.iter()).flat_map(|(l, t)| t.iter().map(|(r, t)| (&l[r.clone()], *t))).collect();
        for token in [("// 설명", Token::Comment), ("main", Token::Function), ("let", Token::Keyword), ("\"글\"", Token::String)] {
            assert!(found.contains(&token), "{token:?} {found:?}");
        }
        for language in ["ts", "tsx", "python", "json", "bash", "toml", "swift", "kotlin"] {
            assert_eq!(highlight(language, &["1"]).len(), 1, "{language}");
        }
        assert!(highlight("없는 언어", &code).is_empty());
    }
}
