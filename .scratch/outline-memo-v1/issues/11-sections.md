# 11: Section

**What to build:** 루트와 모든 **Folder** 안에 **Section**을 만들어 **Folder**와 **Page**를 나눠 묶는다. **Section**은 계층이 아니어서 그 안의 항목은 여전히 그 **Folder**에 직접 들어 있다. 같은 **Page**가 **Folder**마다 다른 **Section**과 순서에 있을 수 있다.

**Blocked by:** 10 Folder 트리

**Status:** ready-for-agent

- [ ] 루트와 **Folder** 안에 **Section**을 만들 수 있고, **Section** 안에 **Section**은 만들 수 없다
- [ ] **Section**에 **Folder**와 **Page**를 모두 넣을 수 있다
- [ ] 새 항목은 커서가 있는 **Section**의 맨 아래에, 커서가 **Section** 밖이면 **Section** 밖 영역의 맨 아래에 들어간다
- [ ] **Section**을 지우면 항목이 같은 **Folder**의 **Section** 밖 영역으로 나온다
- [ ] 같은 **Page**가 **Folder**마다 다른 **Section**과 순서를 가진다
- [ ] headless `nsh test`로 확인한다
