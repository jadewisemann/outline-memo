import type { SidebarRow } from "outline-core";
import type { Command } from "./commands";
import { active } from "./plugins";
import { openSettingsScreen } from "./settingsScreen";
import { focusEditor, focusSidebar, sidebarFocused } from "./Sidebar";
import { openSwitcher } from "./switcher";
import { chooseFolder, current, newFolder, newPage, newSection, openTrash, remove, rename } from "./tree";
import { pageId, workspace } from "./workspace";

/** 사이드바에 있으면 커서가 있는 줄, 아니면 지금 Page. */
function target(): Pick<SidebarRow, "kind" | "id" | "name"> | undefined {
  if (sidebarFocused()) return current();
  const id = pageId();
  return id ? { kind: "page", id, name: workspace()!.vault.pageName() } : undefined;
}

const withTarget = (run: (target: Pick<SidebarRow, "kind" | "id" | "name">) => void) => () => {
  const found = target();
  if (found) run(found);
};

/** 어디에 포커스가 있든 쓰는, 끌 수 없는 명령. */
export const baseCommands: Command[] = [
  { id: "app.switcher", title: "빠른 전환", key: "mod+k", run: () => openSwitcher() },
  { id: "app.settings", title: "설정", key: "mod+,", run: openSettingsScreen },
  {
    id: "app.sidebar",
    title: "사이드바와 편집 화면 오가기",
    key: "mod+0",
    run: () => (sidebarFocused() ? focusEditor() : focusSidebar()),
  },
  { id: "page.new", title: "새 Page", key: "mod+n", run: newPage },
  { id: "page.rename", title: "지금 Page 이름 바꾸기", key: "f2", run: withTarget(rename) },
  { id: "page.folders", title: "Folder에 넣거나 옮기기", key: "mod+shift+m", run: withTarget(chooseFolder) },
  { id: "page.delete", title: "지금 Page 지우기", key: "", run: withTarget(remove) },
  { id: "trash.open", title: "휴지통", key: "mod+alt+backspace", run: openTrash },
  { id: "folder.new", title: "새 Folder", key: "mod+shift+n", run: newFolder },
  { id: "section.new", title: "새 Section", key: "mod+alt+n", run: newSection },
];

/** 켜 둔 Plugin의 것까지, 지금 쓸 수 있는 명령. */
export const appCommands = (): Command[] => [...baseCommands, ...active().flatMap((plugin) => plugin.appCommands ?? [])];
