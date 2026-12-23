import { computed, keymap, signal } from "nsh";
import { Settings } from "outline-core";
import type { Plugin } from "./plugins";
import { notice } from "./ui";

/** 키를 정하는 데 필요한 만큼의 명령. */
type AnyCommand = { id: string; key: string };

type Values = Record<string, unknown>;

/** 파일에 손으로 쓴 변경을 알아채는 간격(밀리초). */
const POLL = 1000;

let file: Settings | undefined;
const values = signal<Values>({});
const failure = signal<string | null>(null);

let onRead: () => void;

const read = () => {
  values.set(JSON.parse(file!.json()));
  failure.set(file!.error() ?? null);
  onRead();
};

/** `path`의 설정 파일을 열고, 파일이 바뀌면 다시 읽는다. 읽을 때마다 `changed`를 부른다. */
export function openSettings(path: string, changed: () => void) {
  onRead = changed;
  file = new Settings(path);
  read();
  setInterval(() => file!.reload() && read(), POLL);
}

/** `keys`가 가리키는 값을 바꾸고 저장한다. `value`가 없으면 지워서 기본값으로 되돌린다. */
export function change(keys: string[], value?: unknown) {
  try {
    file!.set(keys, value === undefined ? undefined : JSON.stringify(value));
  } catch (error) {
    notice.set(String((error as Error).message ?? error));
  }
  read();
}

/** `keys`가 가리키는 값. 없으면 `undefined`. */
export const setting = (keys: string[]): unknown =>
  keys.reduce<unknown>((value, key) => (value && typeof value === "object" ? (value as Values)[key] : undefined), values());

const section = (name: string): Values => {
  const value = setting([name]);
  return value && typeof value === "object" ? (value as Values) : {};
};

/** 읽을 수 있는 키면 그대로, 아니면 `null`. 빈 글자는 키를 쓰지 않는다는 뜻이다. */
export const validKey = (key: unknown): string | null => {
  if (typeof key !== "string") return null;
  try {
    if (key) keymap.label(key);
    return key.toLowerCase();
  } catch {
    return null;
  }
};

export const pluginOn = (plugin: Plugin): boolean => {
  const value = section("plugins")[plugin.id];
  return typeof value === "boolean" ? value : plugin.on;
};

export const keyOf = (command: AnyCommand): string => validKey(section("keys")[command.id]) ?? command.key;

/** 설정에서 잘못된 곳. 잘못된 값 자리에는 기본값을 쓴다. */
export const problems = computed(() => {
  const found: string[] = [];
  const error = failure();
  if (error) found.push(`설정 파일을 읽을 수 없다: ${error.split("\n")[0]}`);
  for (const [id, value] of Object.entries(section("plugins")))
    if (typeof value !== "boolean") found.push(`plugins.${id}는 true나 false여야 한다`);
  for (const [id, value] of Object.entries(section("keys")))
    if (validKey(value) === null) found.push(`keys.${id}의 키를 알 수 없다: ${String(value)}`);
  return found;
});
