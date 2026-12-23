import type { Command } from "./commands";
import { newPage, renamePage } from "./pages";
import { openSettingsScreen } from "./settingsScreen";
import { focusEditor, focusSidebar, sidebarFocused } from "./Sidebar";
import { workspace } from "./workspace";

/** 어디에 포커스가 있든 쓰는 명령. */
export const appCommands: Command[] = [
  { id: "app.settings", title: "설정", key: "mod+,", run: openSettingsScreen },
  { id: "app.sidebar", title: "사이드바와 편집 화면 오가기", key: "mod+0", run: () => (sidebarFocused() ? focusEditor() : focusSidebar()) },
  { id: "page.new", title: "새 Page", key: "mod+n", run: newPage },
  {
    id: "page.rename",
    title: "지금 Page 이름 바꾸기",
    key: "f2",
    run() {
      const { page, vault } = workspace()!;
      renamePage(page.id, vault.pageName(page.id));
    },
  },
];
