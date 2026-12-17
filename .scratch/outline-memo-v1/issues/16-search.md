# 16: 검색

**What to build:** 빠른 전환 창에서 **Vault** 전체의 글자를 검색하고, 결과에서 해당 **Block**으로 바로 이동한다.

**Blocked by:** 15 Cmd+K 빠른 전환과 Vault 여러 개

**Status:** needs-info

**시작 전에 사용자가 정할 것:** 빠른 전환 창에서 **Page** 찾기와 글자 검색을 나누는 방법. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] SQLite FTS5 색인으로 **Vault** 전체 글자를 검색한다
- [ ] **Block** 내용을 고치면 색인에 반영된다
- [ ] 결과를 고르면 그 **Page**가 열리고 해당 **Block**으로 커서가 간다
- [ ] headless `nsh test`로 확인한다
