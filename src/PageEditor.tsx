import { cleanup, keymap, signal } from "nsh";
import { Editor, type EditorFoldRange, type EditorRef, type EditorSelection } from "nsh/base";
import type { BlockCommand, Change, OpenPage, Vault } from "outline-core";

/** Page 하나를 편집기 하나로 보여 준다(ADR 0002). */
export function PageEditor(props: { vault: Vault; page: OpenPage }) {
  let editor!: EditorRef;
  let selection: EditorSelection = { anchor: { line: 0, column: 0 }, head: { line: 0, column: 0 } };
  let unbind: (() => void) | undefined;
  // 결과를 기다리는 실행 취소와 다시 실행의 수.
  let history = 0;

  const foldRanges = signal<EditorFoldRange[]>([]);

  const release = () => {
    unbind?.();
    unbind = undefined;
  };
  const apply = (change: Change) => {
    if (change.undo) editor.run("undo");
    editor.edit(change.edits);
    editor.setSelections([change.selection]);
    selection = change.selection;
    refold();
  };
  const refold = () => {
    const { ranges, folded } = props.vault.folding();
    if (ranges) foldRanges.set(ranges);
    editor.setFolds(folded);
  };
  const fold = (folded: boolean) => () => {
    if (props.vault.fold(selection, folded)) refold();
  };
  // 접기는 표시를 누르거나 커서가 접힌 곳으로 들어가도 바뀐다. 편집 때문에 잠깐 풀렸다가
  // 다시 접힌 것과 구별하려고, 알림에 담긴 값 대신 지금 값을 읽는다.
  const refolded = async () => {
    const text = await editor.value();
    props.vault.refolded(text, await editor.folds());
  };
  const block = (command: BlockCommand) => () => {
    const change = props.vault.run(command, selection);
    if (change) apply(change);
  };
  const travel = (command: "undo" | "redo") => async () => {
    history++;
    editor.run(command);
    props.vault.sync(await editor.value());
    refold();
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
        "mod+up": fold(true),
        "mod+down": fold(false),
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
    else refold();
  };

  return (
    <Editor
      ref={(ref) => {
        editor = ref;
        refold();
      }}
      testID="page"
      class="flex-1"
      accessibilityLabel={props.page.name}
      defaultValue={props.page.text}
      autoFocus
      autoIndent={false}
      autoClose={false}
      softWrap
      lineNumbers={false}
      foldRanges={foldRanges()}
      tabSize={2}
      onFocus={bind}
      onBlur={release}
      onSelectionChange={({ selections }) => (selection = selections[selections.length - 1])}
      onChange={({ value }) => save(value)}
      onFoldChange={refolded}
    />
  );
}
