# 02: 뼈대: Page 하나에 Block 쓰고 저장

**What to build:** 앱을 열면 **Vault** 하나와 **Page** 하나가 열리고, `- `로 시작하는 **Block**을 입력한다. `Enter`를 누르면 같은 깊이에 새 **Block**이 생긴다. 앱을 다시 열면 내용과 마지막으로 보던 **Vault**·**Page**가 그대로 열린다. **Core**(Rust)와 화면(TSX), headless 테스트가 처음으로 끝까지 연결되는 티켓이다.

**Blocked by:** 01 시제품: nsh 가정 확인

**Status:** ready-for-agent

- [ ] **Vault**는 SQLite 파일 하나이고, **Block**마다 고유 ID가 저장된다
- [ ] `Enter`로 같은 깊이에 새 **Block**이 생긴다
- [ ] 각 **Block**이 `- `로 시작하는 줄로 보인다
- [ ] 앱을 다시 열면 마지막 **Vault**와 **Page**, 그 내용이 그대로 열린다
- [ ] 위 동작을 headless `nsh test`로 확인한다
