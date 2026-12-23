# outline-memo

키보드로 쓰는 로컬 우선 아웃라이너 메모 앱이다(가칭). [nsh](https://nsh.dev)로 만들고 첫 버전은 macOS만 지원한다.

- 명세와 할 일: [GitHub Issues](https://github.com/jadewisemann/outline-memo/issues)
- 용어: `GLOSSARY.md`, 결정: `docs/adr/`

## 개발

nsh 0.10.1과 Rust가 필요하다.

```sh
nsh run                             # 창으로 실행
nsh check                           # 타입 검사
nsh test                            # 앱 테스트(headless)
(cd ext/outline-core && cargo test) # Core 테스트
```

설치용 앱은 `nsh package --target macos --sign -`로 만든다.

## 기본 키

모든 명령은 `Cmd+K`를 누르고 `>`를 쓰면 찾을 수 있고, 키는 설정(`Cmd+,`)에서 바꾼다.

| 키 | 하는 일 |
|---|---|
| `Enter` / `Shift+Enter` | 새 Block / Block 안에서 줄바꿈 |
| `Tab` / `Shift+Tab` | 들여쓰기 / 내어쓰기 |
| `Alt+Shift+위아래` | Block이나 사이드바의 항목 옮기기 |
| `Cmd+위` / `Cmd+아래` | 자식 접기 / 펼치기 |
| `Cmd+B` / `Cmd+I` | 굵게 / 기울임 |
| `Cmd+Enter` | 할 일로 만들기와 완료 바꾸기 |
| `Cmd+O` | 커서가 닿은 링크 따라가기 |
| `Cmd+D`, `Alt+클릭` | 커서 늘리기 |
| `Cmd+K` / `Cmd+Shift+F` | 빠른 전환 / 전체 검색 |
| `Cmd+0` | 사이드바와 편집 화면 오가기 |
| `Cmd+N` / `Cmd+Shift+N` / `Cmd+Alt+N` | 새 Page / Folder / Section |
| `F2` / `Cmd+Shift+M` | 이름 바꾸기 / Folder에 넣거나 옮기기 |
| `Cmd+Backspace` (사이드바) | 지우기. Page는 휴지통으로 간다 |
| `Cmd+Alt+Backspace` | 휴지통 |
| `Cmd+Shift+B` | Backlink 펼치고 접기 |
| `Cmd+Shift+D` | 문단처럼 보기 |
| `Cmd+J` (저널) | 오늘의 Journal Page. 저널은 기본으로 꺼져 있다 |
| `Cmd+Shift+C` (Block 참조) | Block의 참조 복사. Block 참조는 기본으로 꺼져 있다 |

Vault와 설정 파일은 `~/Library/Application Support/outline-memo`에 있다.

## 구조

```text
App.tsx            앱의 시작. 마지막 Vault와 Page를 연다
src/               화면(TSX)
src/plugins/       설정에서 끄고 켜는 기능. 하나에 파일 하나이고 `index.ts`에 등록한다
ext/outline-core/  Core(Rust): Block 트리와 Vault 저장
```
