# 03: Block 구조 편집

**What to build:** **Block**을 `Tab`/`Shift+Tab`으로 들여쓰고 내어쓰며, `Alt+Shift+↑/↓`로 위아래로 옮긴다. 이때 자식 **Block**이 함께 움직인다. **Block** 하나에 여러 줄을 쓸 수 있다. 편집·이동·들여쓰기를 거쳐도 **Block** ID는 바뀌지 않는다.

**Blocked by:** 02 뼈대: Page 하나에 Block 쓰고 저장

**Status:** needs-info

**시작 전에 사용자가 정할 것:** **Block** 안에서 줄을 바꾸는 키, **Block**의 둘째 줄부터를 어떻게 들여쓸지, 들여쓰기 한 단계의 칸 수, 실행 취소가 **Block** 구조 변경까지 되돌리는 범위. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] `Tab`/`Shift+Tab`이 자식과 함께 들여쓰고 내어쓴다
- [ ] `Alt+Shift+↑/↓`가 자식과 함께 **Block**을 옮긴다
- [ ] **Block** 하나에 여러 줄을 쓸 수 있다
- [ ] 편집·이동·들여쓰기 뒤에도 **Block** ID가 유지되는지 `cargo test`로 확인한다
- [ ] 키 동작은 headless `nsh test`로 확인한다
