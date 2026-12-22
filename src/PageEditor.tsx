import { cleanup, keymap } from "nsh";
import { Editor, type EditorRef, type EditorSelection } from "nsh/base";
import type { BlockCommand, Change, OpenPage, Vault } from "outline-core";

/** Page 하나를 편집기 하나로 보여 준다(ADR 0002). */
export function PageEditor(props: { vault: Vault; page: OpenPage }) {
  let editor!: EditorRef;
  let selection: EditorSelection = { anchor: { line: 0, column: 0 }, head: { line: 0, column: 0 } };
  let unbind: (() => void) | undefined;
  // 결과를 기다리는 실행 취소와 다시 실행의 수.
  let history = 0;

  const release = () => {
    unbind?.();
    unbind = undefined;
  };
  const apply = (change: Change) => {
    if (change.undo) editor.run("undo");
    editor.edit(change.edits);
    editor.setSelections([change.selection]);
    selection = change.selection;
  };
  const block = (command: BlockCommand) => () => {
    const change = props.vault.run(command, selection);
    if (change) apply(change);
  };
  const travel = (command: "undo" | "redo") => async () => {
    history++;
    editor.run(command);
    props.vault.sync(await editor.value());
    history--;
  };
  // 편집기가 스스로 쓰는 키를 앱이 먼저 받으려면 두 옵션이 모두 있어야 한다. 다른
  // 입력창의 키는 가져가지 않도록 편집기에 포커스가 있는 동안에만 등록한다.
  const bind = () => {
    release();
    unbind = keymap.bind(
      {
        enter: block("newBlock"),
        "shift+enter": block("lineBreak"),
        tab: block("indent"),
        "shift+tab": block("outdent"),
        "alt+shift+up": block("moveUp"),
        "alt+shift+down": block("moveDown"),
        "mod+z": travel("undo"),
        "mod+shift+z": travel("redo"),
      },
      { when: "always", overFocused: true, repeat: true },
    );
  };
  cleanup(release);

  const save = (text: string) => {
    const change = props.vault.edit(text, history > 0);
    if (change) apply(change);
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
      onSelectionChange={({ selections }) => (selection = selections[selections.length - 1])}
      onChange={({ value }) => save(value)}
    />
  );
}
