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

## 구조

```text
App.tsx            앱의 시작. 마지막 Vault와 Page를 연다
src/               화면(TSX)
ext/outline-core/  Core(Rust): Block 트리와 Vault 저장
```
