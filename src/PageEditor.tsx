import { Clipboard, cleanup, keymap, signal } from "nsh";
import { Editor, type EditorDecoration, type EditorFoldRange, type EditorRef, type EditorSelection } from "nsh/base";
import type { BlockCommand, Change, OpenPage, Vault } from "outline-core";

/** Page 하나를 편집기 하나로 보여 준다(ADR 0002). */
export function PageEditor(props: { vault: Vault; page: OpenPage }) {
  let editor!: EditorRef;
  let selections: EditorSelection[] = [{ anchor: { line: 0, column: 0 }, head: { line: 0, column: 0 } }];
  let unbind: (() => void) | undefined;
  let focused = false;
  // 결과를 기다리는 실행 취소와 다시 실행의 수.
  let history = 0;
  const foldRanges = signal<EditorFoldRange[]>([]);
  /** Block Selection으로 고른 줄의 배경. */
  const picked = signal<EditorDecoration[]>([]);
  /** 상태에 따라 등록하는 키가 달라진다. 보통은 편집기의 키를 그대로 둔다. */
  let mode: "text" | "start" | "blocks" = "text";

  const apply = (change: Change) => {
    if (change.undo) editor.run("undo");
    editor.edit(change.edits);
    editor.setSelections(change.selections);
    selections = change.selections;
    refold();
    show();
  };
  const refold = () => {
    const { ranges, folded } = props.vault.folding();
    if (ranges) foldRanges.set(ranges);
    editor.setFolds(folded);
  };
  const fold = (folded: boolean) => () => {
    if (props.vault.fold(selections[selections.length - 1], folded)) refold();
  };
  // 접기는 표시를 누르거나 커서가 접힌 곳으로 들어가도 바뀐다. 편집 때문에 잠깐 풀렸다가
  // 다시 접힌 것과 구별하려고, 알림에 담긴 값 대신 지금 값을 읽는다.
  const refolded = async () => {
    const text = await editor.value();
    props.vault.refolded(text, await editor.folds());
  };
  const block = (command: BlockCommand) => () => {
    const change = props.vault.run(command, selections);
    if (change) apply(change);
  };
  const travel = (command: "undo" | "redo") => async () => {
    history++;
    editor.run(command);
    props.vault.sync(await editor.value());
    refold();
    selections = await editor.selections();
    history--;
    look();
  };

  // 편집기는 바뀐 텍스트를 알린 다음에 바뀐 선택을 알린다. 텍스트만 바뀌었을 때 옛 선택을
  // 새 텍스트에 맞춰 보면 안 되므로, 선택은 선택이 바뀌었을 때만 본다.
  // 선택이 Block 경계를 넘으면 Block Selection으로 바꾸고, 그동안만 쓰는 키를 등록한다.
  const look = () => {
    const next = props.vault.select(selections);
    if (next) {
      editor.setSelections(next);
      selections = next;
    }
    show();
  };
  /** `fresh`가 아니면 선택이 아직 옛 텍스트의 것이다. */
  const show = (fresh = true) => {
    const { lines } = props.vault.picked();
    if (lines.length > 0 || picked().length > 0) {
      picked.set(
        lines.map(({ first, last }) => ({
          range: { start: { line: first, column: 0 }, end: { line: last, column: 1 } },
          lineClass: "bg-primary/20",
        })),
      );
    }
    let next: typeof mode = lines.length > 0 ? "blocks" : "text";
    if (next === "text" && (fresh ? props.vault.atStart(selections) : mode === "start")) next = "start";
    if (next !== mode) {
      mode = next;
      bind();
    }
  };
  const extend = (down: boolean) => () => {
    const next = props.vault.extend(down);
    if (!next) return editor.run(down ? "selectDown" : "selectUp");
    editor.setSelections(next);
    selections = next;
    show();
  };
  const copy = () => void Clipboard.writeText(props.vault.copy());
  const cut = () => {
    copy();
    block("delete")();
  };
  const paste = async () => {
    const change = props.vault.paste(await Clipboard.readText(), selections);
    if (change) apply(change);
    else editor.run("paste");
  };

  // 편집기가 스스로 쓰는 키를 앱이 먼저 받으려면 두 옵션이 모두 있어야 한다. 다른
  // 입력창의 키는 가져가지 않도록 편집기에 포커스가 있는 동안에만 등록한다.
  const bind = () => {
    unbind?.();
    unbind = undefined;
    if (!focused) return;
    unbind = keymap.bind(
      {
        enter: block("newBlock"),
        "shift+enter": block("lineBreak"),
        tab: block("indent"),
        "shift+tab": block("outdent"),
        "alt+shift+up": block("moveUp"),
        "alt+shift+down": block("moveDown"),
        "shift+up": extend(false),
        "shift+down": extend(true),
        "mod+up": fold(true),
        "mod+down": fold(false),
        "mod+v": paste,
        "mod+z": travel("undo"),
        "mod+shift+z": travel("redo"),
        ...(mode === "start" && { backspace: block("join") }),
        ...(mode === "blocks" && {
          backspace: block("delete"),
          delete: block("delete"),
          "mod+c": copy,
          "mod+x": cut,
        }),
      },
      { when: "always", overFocused: true, repeat: true },
    );
  };
  const focus = (on: boolean) => () => {
    focused = on;
    bind();
  };
  cleanup(focus(false));

  const save = (text: string) => {
    const change = props.vault.edit(text, history > 0);
    if (change) return apply(change);
    refold();
    show(false);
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
      decorations={picked()}
      tabSize={2}
      onFocus={focus(true)}
      onBlur={focus(false)}
      onSelectionChange={(event) => {
        selections = event.selections;
        // 실행 취소한 텍스트를 아직 저장하지 않았으면 저장한 뒤에 본다.
        if (history === 0) look();
      }}
      onChange={({ value }) => save(value)}
      onFoldChange={refolded}
    />
  );
}
