import { cleanup, computed, effect, List, type ListRef, signal, Text, View, type ViewRef } from "nsh";
import type { SidebarRow } from "outline-core";
import { bindKeys, type Command, keyTable } from "./commands";
import { newPage, renamePage } from "./pages";
import { busy, returnFocusTo } from "./ui";
import { openPage, revision, workspace } from "./workspace";

interface SidebarContext {
  /** 커서가 있는 줄. */
  row: SidebarRow | undefined;
  move(by: number): void;
}

let view: ViewRef | undefined;
export const focusSidebar = () => view?.focus();

let toEditor = () => {};
/** 사이드바에서 편집 화면으로 돌아가는 방법. */
export const setFocusEditor = (focus: () => void) => {
  toEditor = focus;
};
export const focusEditor = () => toEditor();

export const sidebarFocused = signal(false);

export const sidebarCommands: Command<SidebarContext>[] = [
  { id: "sidebar.up", title: "위로", key: "up", run: ({ move }) => move(-1) },
  { id: "sidebar.down", title: "아래로", key: "down", run: ({ move }) => move(1) },
  { id: "sidebar.open", title: "열기", key: "enter", run: ({ row }) => row && open(row) },
  { id: "sidebar.leave", title: "편집 화면으로", key: "escape", run: () => focusEditor() },
  { id: "sidebar.new", title: "새 Page", key: "n", run: newPage },
  { id: "sidebar.rename", title: "이름 바꾸기", key: "f2", run: ({ row }) => row && renamePage(row.id, row.name) },
];

function open(row: SidebarRow) {
  openPage(row.id);
  focusEditor();
}

export function Sidebar() {
  let list: ListRef | undefined;
  const rows = computed(() => {
    revision();
    return workspace()?.vault.rows() ?? [];
  });
  /** 커서가 있는 줄의 ID. 줄이 옮겨 다녀도 따라간다. */
  const at = signal<string | null>(null);
  const index = computed(() => Math.max(0, rows().findIndex((row) => row.id === (at() ?? workspace()?.page.id))));
  const move = (by: number) => {
    const next = Math.max(0, Math.min(index() + by, rows().length - 1));
    at.set(rows()[next]?.id ?? null);
    list?.scrollToIndex({ index: next, viewPosition: 0.5, animated: false });
  };
  effect(() => {
    if (sidebarFocused() && !busy()) return bindKeys(keyTable(sidebarCommands, { row: rows()[index()], move }));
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
        keyExtractor={(row) => row.id}
      >
        {(row, n) => (
          <View
            class={`px-2 ${sidebarFocused() && n() === index() ? "bg-primary/20" : ""}`}
            focusable={false}
            onPress={() => {
              at.set(row().id);
              open(row());
            }}
          >
            <Text
              testID="sidebar-row"
              class={`truncate ${row().id === workspace()?.page.id ? "text-primary" : "text-foreground"}`}
            >
              {row().name}
            </Text>
          </View>
        )}
      </List>
    </View>
  );
}
