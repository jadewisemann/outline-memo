import { cleanup } from "nsh";
import { Editor, type EditorRef } from "nsh/base";
import type { OpenPage, Vault } from "outline-core";
import { active } from "./plugins";
import { setFocusEditor } from "./Sidebar";
import { caret } from "./status";
import { decorate, theme } from "./theme";
import { returnFocusTo } from "./ui";
import { workspace } from "./workspace";

/** Page를 문단처럼 이어서 읽기만 하는 화면. */
export function DocumentView(props: { vault: Vault; page: OpenPage }) {
  let editor!: EditorRef;
  const document = props.vault.document(active().flatMap(({ syntax }) => syntax ?? []), props.page.caret);
  cleanup(() => caret.set({ line: 0, column: 0 }));
  return (
    <Editor
      ref={(ref) => {
        editor = ref;
        editor.setSelections([{ anchor: document.caret, head: document.caret }]);
        setFocusEditor(() => editor.focus());
        if (document.caret.line > 0) editor.revealPosition(document.caret, true);
      }}
      testID="document"
      class="flex-1"
      accessibilityLabel={props.page.name}
      defaultValue={document.text}
      readOnly
      autoFocus={workspace()?.focus}
      softWrap
      lineNumbers={false}
      decorations={document.spans.map(decorate)}
      fontSize={theme().fontSize}
      lineHeight={Math.round(theme().fontSize * theme().lineHeight)}
      fontFamily={theme().fontFamily}
      indentGuides={false}
      activeLine={false}
      onFocus={() => returnFocusTo(() => editor.focus())}
      onSelectionChange={({ selections }) => caret.set(selections[selections.length - 1].head)}
    />
  );
}
