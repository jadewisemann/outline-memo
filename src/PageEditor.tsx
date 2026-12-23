import { cleanup, computed, effect, signal, Text, View } from "nsh";
import { Editor, type EditorDecoration, type EditorFoldRange, type EditorRef, type EditorSelection } from "nsh/base";
import type { Change, OpenPage, Vault } from "outline-core";
import { blockCommands } from "./blocks";
import { bindKeys, currentPage, keyTable, type PageContext, type PageMode } from "./commands";
import { reserved } from "./keys";
import { active } from "./plugins";
import { setFocusEditor } from "./Sidebar";
import { decorate, theme } from "./theme";
import { caret, pickedBlocks } from "./status";
import { returnFocusTo } from "./ui";
import { noticeCreated, workspace } from "./workspace";

/** 화면 위아래로 미리 꾸며 두는 줄의 수. */
const MARGIN = 100;

/** Page 하나를 편집기 하나로 보여 준다(ADR 0002). */
export function PageEditor(props: { vault: Vault; page: OpenPage }) {
  let editor!: EditorRef;
  const opened = props.page;
  /** 기다리는 사이에 다른 Page를 열지 않았는지. 열었으면 Core는 이미 그 Page를 다룬다. */
  const live = () => workspace()?.page === opened;
  let selections: EditorSelection[] = [{ anchor: props.page.caret, head: props.page.caret }];
  // 결과를 기다리는 실행 취소와 다시 실행의 수.
  let history = 0;
  const foldRanges = signal<EditorFoldRange[]>([]);
  /** Block Selection으로 고른 줄의 배경. */
  const picked = signal<EditorDecoration[]>([]);
  /** 화면에 보이는 줄. 조금 스크롤할 때마다 다시 꾸미지 않도록 넉넉하게 잡는다. */
  const shown = signal({ first: 0, last: 2 * MARGIN }, { equals: (a, b) => a.first === b.first && a.last === b.last });
  const scrolled = async () => {
    const { start, end } = await editor.visibleRange();
    const round = (line: number) => Math.floor(line / MARGIN) * MARGIN;
    shown.set({ first: Math.max(0, round(start.line) - MARGIN), last: round(end.line) + 2 * MARGIN });
  };
  /** Core의 텍스트가 바뀔 때마다 는다. */
  const revision = signal(0);
  const changed = () => {
    revision.update((n) => n + 1);
    noticeCreated();
  };
  const spans = computed(() => {
    revision();
    return props.vault.spans(active().flatMap(({ syntax }) => syntax ?? []), shown());
  });
  const decorations = computed(() => [...spans().map(decorate), ...picked()]);
  const rowHeight = () => Math.round(theme().fontSize * theme().lineHeight);
  const inserts = computed(() => {
    revision();
    return active()
      .flatMap((plugin) => plugin.inserts?.(props.vault, shown()) ?? [])
      .map((insert, n, all) => {
        // 같은 것을 여러 번 끼울 수 있어서 몇 번째인지로 구별한다.
        const nth = all.slice(0, n).filter(({ id }) => id === insert.id).length;
        return { ...insert, id: `${insert.id} ${nth}`, height: insert.text.split("\n").length * rowHeight() };
      });
  });
  const focused = signal(false);
  const mode = signal<PageMode>("text");

  const apply = (change: Change) => {
    if (change.undo) editor.run("undo");
    editor.edit(change.edits);
    editor.setSelections(change.selections);
    selections = change.selections;
    refold();
    show();
    changed();
  };
  const refold = () => {
    const { ranges, folded } = props.vault.folding();
    if (ranges) foldRanges.set(ranges);
    editor.setFolds(folded);
  };
  const fold = (folded: boolean) => {
    if (props.vault.fold(selections[selections.length - 1], folded)) refold();
  };
  // 접기는 표시를 누르거나 커서가 접힌 곳으로 들어가도 바뀐다. 편집 때문에 잠깐 풀렸다가
  // 다시 접힌 것과 구별하려고, 알림에 담긴 값 대신 지금 값을 읽는다.
  const refolded = async () => {
    const text = await editor.value();
    const folds = await editor.folds();
    if (live()) props.vault.refolded(text, folds);
  };
  const travel = async (command: "undo" | "redo") => {
    history++;
    editor.run(command);
    const text = await editor.value();
    if (!live()) return;
    props.vault.sync(text);
    refold();
    changed();
    const next = await editor.selections();
    if (!live()) return;
    selections = next;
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
    caret.set(selections[selections.length - 1].head);
    show();
  };
  /** `fresh`가 아니면 선택이 아직 옛 텍스트의 것이다. */
  const show = (fresh = true) => {
    const { lines, blocks } = props.vault.picked();
    pickedBlocks.set(blocks);
    if (lines.length > 0 || picked().length > 0) {
      picked.set(
        lines.map(({ first, last }) => ({
          range: { start: { line: first, column: 0 }, end: { line: last, column: 1 } },
          lineClass: "bg-primary/20",
        })),
      );
    }
    let next: PageMode = lines.length > 0 ? "blocks" : "text";
    if (next === "text" && (fresh ? props.vault.atStart(selections) : mode() === "start")) next = "start";
    mode.set(next);
  };
  const extend = (down: boolean) => {
    const next = props.vault.extend(down);
    if (!next) return editor.run(down ? "selectDown" : "selectUp");
    editor.setSelections(next);
    selections = next;
    show();
  };

  const page: PageContext = {
    get editor() {
      return editor;
    },
    vault: props.vault,
    live,
    selections: () => selections,
    apply: (change) => change && apply(change),
    block: (command) => page.apply(props.vault.run(command, selections)),
    fold,
    extend,
    travel,
  };
  const commands = () => [...blockCommands, ...active().flatMap((plugin) => plugin.commands ?? [])];
  effect(() => {
    if (!focused()) return;
    const now = mode();
    const table = keyTable(commands().filter((c) => !c.mode || c.mode === now), page);
    return bindKeys({ ...reserved(), ...table });
  });
  currentPage.set(page);
  cleanup(() => {
    focused.set(false);
    if (currentPage() === page) currentPage.set(null);
  });

  const save = (text: string) => {
    if (!live()) return;
    const change = props.vault.edit(text, history > 0);
    if (change) return apply(change);
    refold();
    show(false);
    changed();
  };

  return (
    <Editor
      ref={(ref) => {
        editor = ref;
        editor.setSelections(selections);
        setFocusEditor(() => editor.focus());
        refold();
        if (props.page.caret.line > 0) editor.revealPosition(props.page.caret, true);
      }}
      testID="page"
      class="flex-1"
      accessibilityLabel={props.page.name}
      defaultValue={props.vault.text()}
      autoFocus={workspace()?.focus}
      autoIndent={false}
      autoClose={false}
      softWrap
      lineNumbers={false}
      foldRanges={foldRanges()}
      decorations={decorations()}
      fontSize={theme().fontSize}
      lineHeight={rowHeight()}
      blocks={inserts().map(({ id, line, height }) => ({ id, line, height }))}
      renderBlock={({ id }) => (
        <View class="ml-4 flex-1 border-l border-border pl-3">
          <Text class="font-mono text-muted-foreground" style={{ fontSize: theme().fontSize, lineHeight: rowHeight() }}>
            {inserts().find((insert) => insert.id === id)?.text ?? ""}
          </Text>
        </View>
      )}
      fontFamily={theme().fontFamily}
      indentGuides={false}
      activeLine={false}
      tabSize={2}
      onFocus={() => {
        focused.set(true);
        returnFocusTo(() => editor.focus());
      }}
      onBlur={() => focused.set(false)}
      onSelectionChange={(event) => {
        selections = event.selections;
        if (selections.length > 1 && !active().some(({ manyCarets }) => manyCarets)) {
          selections = selections.slice(-1);
          editor.setSelections(selections);
        }
        // 실행 취소한 텍스트를 아직 저장하지 않았으면 저장한 뒤에 본다.
        if (history === 0) look();
      }}
      onChange={({ value }) => save(value)}
      onFoldChange={refolded}
      onScroll={scrolled}
    />
  );
}
