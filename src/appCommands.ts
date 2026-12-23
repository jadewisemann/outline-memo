import type { SidebarRow } from "outline-core";
import type { Command } from "./commands";
import { openSettingsScreen } from "./settingsScreen";
import { focusEditor, focusSidebar, sidebarFocused } from "./Sidebar";
import { chooseFolder, current, newFolder, newPage, newSection, rename } from "./tree";
import { workspace } from "./workspace";

/** 사이드바에 있으면 커서가 있는 줄, 아니면 지금 Page. */
function target(): Pick<SidebarRow, "kind" | "id" | "name"> {
  const row = sidebarFocused() && current();
  if (row) return row;
  const { page, vault } = workspace()!;
  return { kind: "page", id: page.id, name: vault.pageName(page.id) };
}

/** 어디에 포커스가 있든 쓰는 명령. */
export const appCommands: Command[] = [
  { id: "app.settings", title: "설정", key: "mod+,", run: openSettingsScreen },
  {
    id: "app.sidebar",
    title: "사이드바와 편집 화면 오가기",
    key: "mod+0",
    run: () => (sidebarFocused() ? focusEditor() : focusSidebar()),
  },
  { id: "page.new", title: "새 Page", key: "mod+n", run: newPage },
  { id: "page.rename", title: "지금 Page 이름 바꾸기", key: "f2", run: () => rename(target()) },
  { id: "page.folders", title: "Folder에 넣거나 옮기기", key: "mod+shift+m", run: () => chooseFolder(target()) },
  { id: "folder.new", title: "새 Folder", key: "mod+shift+n", run: newFolder },
  { id: "section.new", title: "새 Section", key: "mod+alt+n", run: newSection },
];
