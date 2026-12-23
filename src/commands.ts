import { keymap, signal } from "nsh";
import type { EditorRef, EditorSelection } from "nsh/base";
import type { BlockCommand, Change, Vault } from "outline-core";
import { keyOf } from "./settings";

/** 편집기 명령이 쓰는, 지금 열린 Page. */
export interface PageContext {
  /** 이 Page가 아직 열려 있는지. 무언가를 기다린 다음에는 확인하고 쓴다. */
  live(): boolean;
  readonly editor: EditorRef;
  readonly vault: Vault;
  selections(): EditorSelection[];
  /** Core가 돌려준 변경을 편집기에 적용한다. */
  apply(change: Change | null): void;
  block(command: BlockCommand): void;
  fold(folded: boolean): void;
  extend(down: boolean): void;
  travel(command: "undo" | "redo"): void;
}

/** 지금 편집기에 떠 있는 Page. */
export const currentPage = signal<PageContext | null>(null);

/** 이름과 기본 키가 있는 동작 하나. 키는 설정에서 바꾼다. */
export interface Command<Context = void> {
  id: string;
  title: string;
  /** 기본 키. 빈 글자면 키 없이 명령 목록에서만 부른다. */
  key: string;
  /** 이 상태에서만 키를 가져간다. 보통은 편집기의 키를 그대로 둔다. */
  mode?: PageMode;
  /** 이 명령이 할 일이 아니면 `false`를 돌려줘 같은 키의 다음 명령으로 넘긴다. */
  run(context: Context): unknown;
}

export type PageCommand = Command<PageContext>;

/** `start`: 커서가 Block 맨 앞에 있다. `blocks`: Block Selection이다. */
export type PageMode = "text" | "start" | "blocks";

export type KeyTable = Record<string, () => void>;

/** 같은 키를 쓰는 명령은 앞에서부터 물어본다. */
export function keyTable<Context>(commands: Command<Context>[], context: Context): KeyTable {
  const byKey = new Map<string, Command<Context>[]>();
  for (const command of commands) {
    const key = keyOf(command);
    if (key) byKey.set(key, [...(byKey.get(key) ?? []), command]);
  }
  return Object.fromEntries(
    [...byKey].map(([key, commands]) => [key, () => void commands.some((c) => c.run(context) !== false)]),
  );
}

/**
 * 편집기가 스스로 쓰는 키를 앱이 먼저 받으려면 `when`과 `overFocused`가 모두 있어야
 * 한다. 다른 입력창의 키는 가져가지 않도록 그 화면에 포커스가 있는 동안에만 등록한다.
 */
export const bindKeys = (table: KeyTable) =>
  keymap.bind(table, { when: "always", overFocused: true, repeat: true });
