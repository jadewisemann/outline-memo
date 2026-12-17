# Page 하나를 편집기 하나에 띄운다

**Page** 전체를 nsh 편집기 하나에 띄우고, **Block** 구조는 들여쓰기와 줄에서 읽어 낸다. Logseq처럼 **Block**마다 편집기를 따로 두는 방식이 더 흔하지만, 이 앱은 커서가 여러 **Block**에 걸쳐 있어야 하고 TUI처럼 하나의 텍스트로 보여야 한다. nsh 편집기는 멀티 커서와 접기를 이미 지원하므로, 앱은 **Block** 경계에서 선택을 멈추거나 **Block Selection**으로 바꾸는 규칙과, 편집할 때마다 줄과 **Block** ID를 맞추는 일만 직접 만든다.

## Considered Options

- **Block**마다 편집기: **Block** ID 관리는 쉽지만, 여러 편집기에 흩어진 커서와 **Block** 경계를 넘는 이동을 직접 구현해야 하고, 포커스가 바뀔 때마다 TUI 같은 느낌이 깨진다.

## Consequences

편집기는 텍스트가 바뀌면 바뀐 전체 텍스트만 앱에 넘긴다(`onChange`). 줄과 **Block** ID를 맞추려면, 이 앱의 문법을 맡는 하이라이터(`EditorHighlighter`)를 등록해 편집마다 오는 변경 범위(`EditorTextEdit`)를 받거나, 이전 텍스트와 비교해야 한다. 이 계층은 **Core**에 둔다. 잘라서 붙인 **Block**이 ID를 잃지 않게 하려면 클립보드에 ID를 함께 실어야 한다.

편집기는 VS Code식 기본 키(`Enter` 줄바꿈, `Tab` 들여쓰기, `Alt+Shift+↑/↓` 줄 복제, `Cmd+↑/↓` 문서 처음·끝, `Escape` 커서 하나로)를 가지고 있고, 포커스를 가진 동안에는 이 키를 앱의 키보다 먼저 처리한다. nsh 키맵의 `overFocused` 옵션으로 등록한 키는 편집기의 기본 키보다 먼저 처리되도록 되어 있어서(시제품에서 확인한다), 앱은 이 방식으로 키를 받고 편집기의 `run(command)`과 선택 지정(`setSelections`)으로 **Block** 단위 동작을 실행한다. 설정에서 바꾼 키도 같은 방식으로 등록한다. 선택이 **Block** 경계를 넘을 때 **Block Selection**으로 바꾸는 일은 선택 변경 알림(`onSelectionChange`)을 받아 처리한다.
