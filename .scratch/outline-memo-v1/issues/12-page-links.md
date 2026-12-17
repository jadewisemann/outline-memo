# 12: Page Link

**What to build:** `[[Page 이름]]`으로 다른 **Page**를 가리키고 키로 따라간다. 없는 **Page**로 가는 링크를 써도 그 순간에는 **Page**가 생기지 않고, 따라 들어가 처음 입력할 때 루트에 만들어진다. **Page** 이름을 바꾸면 **Vault**의 모든 **Page Link**가 함께 바뀐다.

**Blocked by:** 06 Plugin 틀과 마크다운 서식, 09 여러 Page와 이름 규칙

**Status:** needs-info

**시작 전에 사용자가 정할 것:** **Page** 이름 변경으로 고친 **Page Link**를 실행 취소로 되돌리는 범위. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] `[[ ]]`가 **Page Link**로 표시되고 **Marker**가 남는다
- [ ] **Page Link**를 키로 따라가면 정규화한 이름으로 **Page**를 찾아 연다
- [ ] 없는 **Page**로 가는 링크를 써도 **Page**가 생기지 않는다
- [ ] 그 링크를 따라가 첫 입력을 하면 **Page**가 루트에 만들어진다
- [ ] **Page** 이름을 바꾸면 모든 **Page Link**가 새 이름으로 바뀐다
- [ ] headless `nsh test`로 확인한다
