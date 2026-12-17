# 10: Folder 트리

**What to build:** 사이드바에서 **Folder**와 **Page**를 트리로 본다. **Folder** 안에 **Folder**를 만들고, **Page** 하나를 여러 **Folder**에 넣는다. **Folder**를 지워도 **Page**는 남는다. **Folder**마다 직접 정한 순서와 이름순 가운데 하나를 고르고, `Alt+Shift+↑/↓`로 항목을 옮긴다. 사이드바와 편집 화면 사이를 키보드로 오간다.

**Blocked by:** 09 여러 Page와 이름 규칙

**Status:** needs-info

**시작 전에 사용자가 정할 것:** 사이드바와 편집 화면 사이를 오가는 키. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] **Folder**를 중첩해서 만들 수 있다
- [ ] **Page** 하나를 여러 **Folder**에 넣을 수 있고, 같은 **Folder** 안에는 한 번만 들어간다
- [ ] **Folder**를 지우면 그 안의 **Page**는 그 **Folder**에서만 빠진다
- [ ] 어느 **Folder**에도 없는 **Page**는 루트에 보인다
- [ ] **Folder**마다 직접 정한 순서와 이름순을 고를 수 있고, 기본은 직접 정한 순서다
- [ ] 사이드바에서 `Alt+Shift+↑/↓`로 항목 순서를 바꾼다
- [ ] 사이드바와 편집 화면 사이를 키로 오간다
- [ ] headless `nsh test`로 확인한다
