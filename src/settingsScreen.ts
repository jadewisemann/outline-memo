import { keymap } from "nsh";
import { commandGroups } from "./keys";
import { plugins } from "./plugins";
import { change, keyOf, pluginOn, problems, validKey } from "./settings";
import { captureKey, type Choice, notice, openPalette } from "./ui";

const label = (key: string) => (key ? keymap.label(key) : "없음");

/** 글자를 띄어쓰기로 나눠 모두 들어 있는 것만 남긴다. */
export const matching = (choices: Choice[], query: string) => {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return choices.filter(({ label, detail }) => {
    const text = `${label} ${detail ?? ""}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
};

const pluginChoices = (): Choice[] =>
  plugins.map((plugin) => ({
    key: `plugin ${plugin.id}`,
    label: `${pluginOn(plugin) ? "[x]" : "[ ]"} ${plugin.title}`,
    detail: "Plugin",
    run() {
      change(["plugins", plugin.id], !pluginOn(plugin));
      return "stay";
    },
  }));

async function changeKey(id: string, title: string) {
  const key = await captureKey();
  if (key === null) return;
  if (validKey(key) === null) return notice.set(`쓸 수 없는 키: ${key}`);
  const same = commandGroups()
    .flatMap((group) => group.commands)
    .find((command) => command.id !== id && keyOf(command) === key);
  change(["keys", id], key);
  notice.set(`${title}: ${label(key)}${same ? ` ('${same.title}'에서도 쓰는 키)` : ""}`);
}

const keyChoices = (): Choice[] =>
  commandGroups().flatMap((group) =>
    group.commands.map((command) => ({
      key: `key ${command.id}`,
      label: `${group.title}: ${command.title}`,
      detail: label(keyOf(command)),
      run() {
        openPalette({
          id: "key",
          placeholder: `${command.title} (${label(keyOf(command))})`,
          choices: (query) =>
            matching(
              [
                { key: "press", label: "새 키 누르기", run: () => void changeKey(command.id, command.title) },
                { key: "default", label: "기본 키로 되돌리기", detail: label(command.key), run: () => change(["keys", command.id]) },
                { key: "none", label: "키 없애기", run: () => change(["keys", command.id], "") },
              ],
              query,
            ),
        });
        return "stay";
      },
    })),
  );

export function openSettingsScreen() {
  openPalette({
    id: "settings",
    placeholder: "설정 찾기",
    choices: (query) => [
      ...problems().map((problem) => ({ key: problem, label: problem, detail: "설정 파일", run: () => "stay" })),
      ...matching([...pluginChoices(), ...keyChoices()], query),
    ],
  });
}
