# 20: 가져오기·내보내기

**What to build:** **Vault**를 **Page**마다 `.md` 파일 하나씩 한 폴더에 평평하게 내보낸다. 파일 맨 위 front matter에 **Page** 이름과 소속 **Folder** 경로 목록을 적고, 본문은 편집기에 보이는 텍스트 그대로다. 같은 형식을 다시 가져와 **Page**, **Block** 트리, **Folder** 소속을 복원한다.

**Blocked by:** 10 Folder 트리

**Status:** needs-info

**시작 전에 사용자가 정할 것:** 가져올 때 **Page** 이름이 겹치면 어떻게 할지. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] **Page**마다 `.md` 파일 하나가 평평하게 만들어진다
- [ ] front matter에 **Page** 이름과 소속 **Folder** 경로 목록이 적힌다
- [ ] 본문이 편집기에 보이는 텍스트와 같다
- [ ] 내보낸 뒤 빈 **Vault**로 가져오면 같은 **Page**, **Block** 트리, **Folder** 소속이 복원된다
- [ ] headless `nsh test`로 확인한다
