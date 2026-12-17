# 18: 멀티 커서

**What to build:** `Cmd+D`로 같은 단어를 다음 위치에서 하나 더 선택하고, `Alt+클릭`으로 여러 **Block**에 커서를 둔다. 커서가 여러 개일 때 하나라도 선택이 **Block** 경계를 넘으면 모든 커서가 **Block Selection**으로 바뀌고, 결과는 떨어진 여러 묶음일 수 있다. 이 **Plugin**을 끄면 커서가 늘어나지 않는다.

**Blocked by:** 05 Block Selection, 06 Plugin 틀과 마크다운 서식

**Status:** ready-for-agent

- [ ] `Cmd+D`가 다른 **Block**에 있는 같은 단어까지 커서를 늘린다
- [ ] `Alt+클릭`으로 여러 **Block**에 커서를 두고 동시에 입력한다
- [ ] 하나라도 경계를 넘으면 모든 커서가 **Block Selection**으로 바뀐다
- [ ] 떨어진 여러 묶음의 **Block Selection**에 **Block** 명령이 한꺼번에 적용된다
- [ ] **Plugin**을 끄면 `Cmd+D`와 `Alt+클릭`이 커서를 늘리지 않는다
- [ ] headless `nsh test`로 확인한다
