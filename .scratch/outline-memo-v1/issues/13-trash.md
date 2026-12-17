# 13: 휴지통

**What to build:** 지운 **Page**는 휴지통으로 가고 30일 안에는 되살릴 수 있다. 30일이 지나면 영구 삭제된다. 지운 **Page**를 가리키던 **Page Link**는 그대로 남고, 따라가면 없는 **Page**로 가는 링크와 똑같이 동작한다.

**Blocked by:** 12 Page Link

**Status:** needs-info

**시작 전에 사용자가 정할 것:** 휴지통을 비우는 시점. 정하면 이 줄을 결정 내용으로 바꾸고 Status를 `ready-for-agent`로 바꾼다.

- [ ] **Page**를 지우면 휴지통으로 간다
- [ ] 휴지통에서 **Page**를 되살릴 수 있다
- [ ] 30일이 지난 **Page**는 영구 삭제된다(테스트 시계로 시간을 옮겨 확인한다)
- [ ] 지운 **Page**로 가던 **Page Link**가 남고, 따라가면 없는 **Page** 링크처럼 동작한다
- [ ] headless `nsh test`로 확인한다
