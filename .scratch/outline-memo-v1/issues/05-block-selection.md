# 05: Block Selection

**What to build:** 커서가 하나일 때 `Shift+↓` 등으로 선택을 늘리다가 **Block** 경계를 넘으면 **Block** 전체가 선택된다(**Block Selection**). 이 상태에서 들여쓰기, 이동, 삭제, 복사를 한꺼번에 한다. 잘라서 다른 곳에 붙여도 같은 **Block**(같은 ID)으로 남는다.

**Blocked by:** 03 Block 구조 편집

**Status:** needs-info

**시작 전에 사용자가 정할 것:** `Escape`를 **Block Selection**에 쓸지. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] **Block** 안에서는 글자 단위로 선택된다
- [ ] 선택이 **Block** 경계를 넘으면 **Block Selection**으로 바뀐다
- [ ] **Block Selection** 상태에서 들여쓰기·이동·삭제·복사가 된다
- [ ] 잘라 붙인 **Block**의 ID가 유지되는지 `cargo test`로 확인한다
- [ ] 선택 동작은 headless `nsh test`로 확인한다
