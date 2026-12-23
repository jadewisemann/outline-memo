import { cleanup, effect, List, type ListRef, signal, Text, View, type ViewRef } from "nsh";
import type { SidebarRow } from "outline-core";
import { bindKeys, type Command, keyTable } from "./commands";
import { current, cursor, moveTo, remove, rename, rows, setOpen, shift, toggleSort } from "./tree";
import { busy, returnFocusTo } from "./ui";
import { openPage, workspace } from "./workspace";

let view: ViewRef | undefined;
export const focusSidebar = () => view?.focus();

let toEditor = () => {};
/** 사이드바에서 편집 화면으로 돌아가는 방법. */
export const setFocusEditor = (focus: () => void) => {
  toEditor = focus;
};
export const focusEditor = () => toEditor();

export const sidebarFocused = signal(false);

const withRow = (run: (row: SidebarRow) => void) => () => {
  const row = current();
  if (row) run(row);
};

export const sidebarCommands: Command[] = [
  { id: "sidebar.up", title: "위로", key: "up", run: () => moveTo(cursor() - 1) },
  { id: "sidebar.down", title: "아래로", key: "down", run: () => moveTo(cursor() + 1) },
  { id: "sidebar.open", title: "열기", key: "enter", run: withRow(open) },
  {
    id: "sidebar.expand",
    title: "Folder 펼치기",
    key: "right",
    run: withRow((row) => row.kind === "folder" && setOpen(row, true)),
  },
  {
    id: "sidebar.collapse",
    title: "Folder 접기",
    key: "left",
    run: withRow((row) => {
      if (row.kind === "folder" && row.open) setOpen(row, false);
      else moveTo(rows().findIndex(({ id }) => id === row.place.folder));
    }),
  },
  { id: "sidebar.leave", title: "편집 화면으로", key: "escape", run: () => focusEditor() },
  { id: "sidebar.rename", title: "이름 바꾸기", key: "f2", run: withRow(rename) },
  { id: "sidebar.delete", title: "지우기", key: "mod+backspace", run: withRow(remove) },
  { id: "sidebar.moveUp", title: "위로 옮기기", key: "alt+shift+up", run: () => shift(false) },
  { id: "sidebar.moveDown", title: "아래로 옮기기", key: "alt+shift+down", run: () => shift(true) },
  { id: "sidebar.sort", title: "직접 정한 순서와 이름순 바꾸기", key: "mod+alt+s", run: toggleSort },
];

function open(row: SidebarRow) {
  if (row.kind === "folder") return setOpen(row, !row.open);
  if (row.kind === "section") return;
  openPage(row.id);
  moveTo(rows().findIndex(({ key }) => key === row.key));
}

const label = ({ kind, name, depth, open }: SidebarRow) =>
  "  ".repeat(depth) + (kind === "folder" ? (open ? "▾ " : "▸ ") : kind === "section" ? "── " : "") + name;

export function Sidebar() {
  let list: ListRef | undefined;
  effect(() => {
    if (cursor() >= 0) list?.scrollToIndex({ index: cursor(), viewPosition: 0.5, animated: false });
  });
  effect(() => {
    if (sidebarFocused() && !busy()) return bindKeys(keyTable(sidebarCommands, undefined));
  });
  cleanup(() => sidebarFocused.set(false));
  return (
    <View
      ref={(ref) => {
        view = ref;
      }}
      testID="sidebar"
      class="w-64 border-r border-border font-mono"
      focusable
      onFocus={() => {
        sidebarFocused.set(true);
        returnFocusTo(focusSidebar);
      }}
      onBlur={() => sidebarFocused.set(false)}
    >
      <List
        ref={(ref) => {
          list = ref;
        }}
        class="flex-1"
        each={rows()}
        keyExtractor={(row) => row.key}
      >
        {(row, n) => (
          <View
            class={`px-2 ${sidebarFocused() && n() === cursor() ? "bg-primary/20" : ""}`}
            focusable={false}
            onPress={() => {
              moveTo(n());
              open(row());
            }}
          >
            <Text
              testID="sidebar-row"
              class={`truncate ${row().kind === "section" ? "text-muted-foreground" : row().id === workspace()?.page.id ? "text-primary" : "text-foreground"}`}
            >
              {label(row())}
            </Text>
          </View>
        )}
      </List>
    </View>
  );
}
