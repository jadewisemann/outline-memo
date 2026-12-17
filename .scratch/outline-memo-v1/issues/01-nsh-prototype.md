# 01: 시제품: nsh 가정 확인

**What to build:** 명세가 기대는 nsh 기능이 실제로 되는지 작은 시제품으로 확인하고, 결론을 이 파일의 `## Comments`에 남긴다. 결과에 따라 02 이후 티켓의 방식이 바뀔 수 있으므로 다른 티켓보다 먼저 한다.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] 편집기 장식의 글자 크기로 헤딩 줄을 키울 수 있는지, 줄 높이가 함께 커지는지 확인했다
- [ ] `overFocused`로 편집기 포커스 중에도 `Enter`·`Tab`·`Shift+Tab`을 앱이 먼저 받는지 확인했다(`when` 조건 포함)
- [ ] 한글을 조합하는 중에 `Enter`를 눌렀을 때 조합이 먼저 끝나고 앱 동작이 이어지는지 확인했다
- [ ] headless `nsh test`에서 키 입력, 글자 입력, 앱 다시 열기가 되고 Rust nshm 크레이트가 실제로 연결되는지 확인했다
- [ ] 테스트에서 내용이 미리 있는 **Vault**로 시작하는 방법을 정했다
- [ ] 확인 결과 명세나 ADR과 어긋나는 점이 있으면 사용자에게 알렸다
