import { blockCommands } from "./blocks";
import type { Command, KeyTable } from "./commands";
import { baseCommands } from "./appCommands";
import { plugins } from "./plugins";
import { sidebarCommands } from "./Sidebar";

export interface CommandGroup {
  title: string;
  commands: Pick<Command<never>, "id" | "title" | "key" | "mode">[];
}

const pageGroups = (): CommandGroup[] => [
  { title: "편집", commands: blockCommands },
  ...plugins.flatMap(({ title, commands = [] }) => (commands.length ? [{ title, commands }] : [])),
];

/** 설정에서 키를 바꿀 수 있는 모든 명령. */
export const commandGroups = (): CommandGroup[] => [
  { title: "앱", commands: baseCommands },
  ...plugins.flatMap(({ title, appCommands = [] }) => (appCommands.length ? [{ title, commands: appCommands }] : [])),
  { title: "사이드바", commands: sidebarCommands },
  ...pageGroups(),
];

/**
 * 편집 명령의 기본 키는 다른 키로 옮기거나 Plugin을 꺼도 편집기에 넘기지 않는다.
 * 넘기면 편집기가 아웃라인을 모르는 제 동작을 한다. `Enter`만은 들어온 줄바꿈을 새
 * Block으로 바꾸므로 넘겨도 된다.
 */
export const reserved = (): KeyTable =>
  Object.fromEntries(
    pageGroups()
      .flatMap((group) => group.commands)
      .filter(({ key, mode }) => key && key !== "enter" && !mode)
      .map(({ key }) => [key, () => {}]),
  );
