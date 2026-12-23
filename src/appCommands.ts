import type { Command } from "./commands";
import { openSettingsScreen } from "./settingsScreen";

/** 어디에 포커스가 있든 쓰는 명령. */
export const appCommands: Command[] = [
  { id: "app.settings", title: "설정", key: "mod+,", run: () => openSettingsScreen() },
];
