# outline-memo

키보드로 다루는 로컬 우선 아웃라이너 메모 앱이다. 내용은 **Block** 트리로 쓰고, **Page**와 **Folder**로 파일과 폴더처럼 찾아 들어간다.

## Language

**Block**:
아웃라인을 이루는 가장 작은 항목. 들여쓰기로 다른 **Block**의 자식이 된다.
_Avoid_: 노드, 항목, 줄, bullet

**Page**:
**Block** 트리 하나를 담는 단위로, 사용자에게는 파일처럼 보인다.
_Avoid_: 노트, 문서, 파일

**Folder**:
**Page**를 묶어 보여 주는 이름 있는 계층. **Page** 하나가 여러 **Folder**에 동시에 들어 있을 수 있고, **Folder** 안에 **Folder**를 둘 수 있다.
_Avoid_: 디렉터리, 네임스페이스, 태그
