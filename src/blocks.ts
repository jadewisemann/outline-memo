import { Clipboard } from "nsh";
import type { BlockCommand } from "outline-core";
import type { PageCommand, PageContext } from "./commands";

const block = (id: string, title: string, key: string, command: BlockCommand): PageCommand => ({
  id: `block.${id}`,
  title,
  key,
  run: (page) => page.block(command),
});

const copy = ({ vault }: PageContext) => void Clipboard.writeText(vault.copy());

/** 끌 수 없는 편집 명령. */
export const blockCommands: PageCommand[] = [
  block("new", "새 Block", "enter", "newBlock"),
  block("lineBreak", "Block 안에서 줄바꿈", "shift+enter", "lineBreak"),
  block("indent", "들여쓰기", "tab", "indent"),
  block("outdent", "내어쓰기", "shift+tab", "outdent"),
  block("moveUp", "위로 옮기기", "alt+shift+up", "moveUp"),
  block("moveDown", "아래로 옮기기", "alt+shift+down", "moveDown"),
  { id: "block.extendUp", title: "위로 선택 늘리기", key: "shift+up", run: (page) => page.extend(false) },
  { id: "block.extendDown", title: "아래로 선택 늘리기", key: "shift+down", run: (page) => page.extend(true) },
  { id: "block.fold", title: "자식 접기", key: "mod+up", run: (page) => page.fold(true) },
  { id: "block.unfold", title: "자식 펼치기", key: "mod+down", run: (page) => page.fold(false) },
  { ...block("join", "앞 Block과 합치기", "backspace", "join"), mode: "start" },
  { ...block("delete", "고른 Block 지우기", "backspace", "delete"), mode: "blocks" },
  { ...block("deleteForward", "고른 Block 지우기", "delete", "delete"), mode: "blocks" },
  { id: "block.copy", title: "고른 Block 복사", key: "mod+c", mode: "blocks", run: copy },
  {
    id: "block.cut",
    title: "고른 Block 잘라내기",
    key: "mod+x",
    mode: "blocks",
    run(page) {
      copy(page);
      page.block("delete");
    },
  },
  {
    id: "block.paste",
    title: "붙이기",
    key: "mod+v",
    async run({ vault, editor, selections, apply, live }) {
      const text = await Clipboard.readText();
      if (!live()) return;
      const change = vault.paste(text, selections());
      if (change) apply(change);
      else editor.run("paste");
    },
  },
  { id: "edit.undo", title: "실행 취소", key: "mod+z", run: (page) => page.travel("undo") },
  { id: "edit.redo", title: "다시 실행", key: "mod+shift+z", run: (page) => page.travel("redo") },
];
