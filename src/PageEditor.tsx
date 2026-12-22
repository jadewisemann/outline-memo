import { keymap, cleanup } from "nsh";
import { Editor, type EditorPosition, type EditorRef } from "nsh/base";
import type { Insertion, OpenPage, Vault } from "outline-core";

/** Page 하나를 편집기 하나로 보여 준다(ADR 0002). */
export function PageEditor(props: { vault: Vault; page: OpenPage }) {
  let editor!: EditorRef;
  let caret: EditorPosition = { line: 0, column: 0 };
  let unbind: (() => void) | undefined;

  const release = () => {
    unbind?.();
    unbind = undefined;
  };
  const insertAt = ({ line, column, text }: Insertion) => {
    const at = { line, column };
    editor.edit([{ range: { start: at, end: at }, text }]);
  };
  const enter = () => {
    const block = props.vault.enter(caret.line, caret.column);
    // 커서 자리면 입력한 것처럼 넣어 커서가 새 Block으로 간다.
    if (block.column === caret.column && block.text.startsWith("\n")) editor.insert(block.text);
    else insertAt(block);
  };
  // 편집기가 스스로 쓰는 키를 앱이 먼저 받으려면 두 옵션이 모두 있어야 한다. 다른
  // 입력창의 키는 가져가지 않도록 편집기에 포커스가 있는 동안에만 등록한다.
  const bind = () => {
    release();
    unbind = keymap.bind(
      { enter },
      { when: "always", overFocused: true, repeat: true },
    );
  };
  cleanup(release);

  const save = (text: string) => {
    const block = props.vault.edit(text);
    if (block) insertAt(block);
  };

  return (
    <Editor
      ref={(ref) => (editor = ref)}
      testID="page"
      class="flex-1"
      accessibilityLabel={props.page.name}
      defaultValue={props.page.text}
      autoFocus
      autoIndent={false}
      autoClose={false}
      softWrap
      lineNumbers={false}
      folding={false}
      tabSize={2}
      onFocus={bind}
      onBlur={release}
      onSelectionChange={({ selections }) => (caret = selections[selections.length - 1].head)}
      onChange={({ value }) => save(value)}
    />
  );
}
