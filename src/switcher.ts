import { keymap } from "nsh";
import { appCommands } from "./appCommands";
import { blockCommands } from "./blocks";
import { currentPage } from "./commands";
import { active } from "./plugins";
import { keyOf } from "./settings";
import { matching } from "./settingsScreen";
import { type Choice, openPalette } from "./ui";
import { attempt, createVault, openPage, otherVaults, pageId, recentPages, switchVault, vaultName, workspace } from "./workspace";

/** 지금 부를 수 있는 모든 명령. */
function commandChoices(): Choice[] {
  const page = currentPage();
  const shown = (command: { id: string; title: string; key: string }, run: () => unknown): Choice => {
    const key = keyOf(command);
    return { key: command.id, label: command.title, detail: key && keymap.label(key), run: () => void run() };
  };
  return [
    ...appCommands().map((command) => shown(command, () => command.run())),
    ...[...blockCommands, ...active().flatMap(({ commands }) => commands ?? [])]
      .filter((command) => !command.mode)
      .map((command) => shown(command, () => page && command.run(page))),
  ];
}

/** 처음부터 맞는 것, 최근에 본 것 순서로. */
function pageChoices(query: string): Choice[] {
  const recent = recentPages();
  const rank = (id: string) => (recent.includes(id) ? recent.indexOf(id) : recent.length);
  const starts = (name: string) => (name.toLowerCase().startsWith(query.toLowerCase()) ? 0 : 1);
  const pages = workspace()!.vault.pages();
  pages.sort((a, b) => starts(a.name) - starts(b.name) || rank(a.id) - rank(b.id));
  return matching(
    pages.map(({ id, name }) => ({ key: id, label: name, detail: id === pageId() ? "지금 Page" : "", run: () => openPage(id) })),
    query,
  );
}

const vaultChoices = (query: string): Choice[] =>
  matching(
    otherVaults().map((path) => ({ key: path, label: vaultName(path), detail: "Vault", run: () => switchVault(path) })),
    query,
  );

function newChoices(query: string): Choice[] {
  const name = query.trim();
  if (!name) return [];
  const { vault } = workspace()!;
  const exists = vault.pages().some((page) => page.name.toLowerCase() === name.toLowerCase());
  return [
    ...(exists ? [] : [{ key: "new page", label: `새 Page '${name}'`, run: () => attempt(() => openPage(vault.createPage(name))) ?? undefined }]),
    { key: "new vault", label: `새 Vault '${name}'`, run: () => createVault(name) },
  ];
}

/** 이름으로 Page와 Vault를 찾아 연다. `>`로 시작하면 명령을, Plugin이 정한 글자면 그것을 찾는다. */
export const openSwitcher = (query = "") =>
  openPalette({
    id: "switcher",
    placeholder: ["Page나 Vault 이름", ">명령", ...active().flatMap(({ finder }) => (finder ? `${finder.prefix}${finder.title}` : []))].join("   "),
    query,
    choices(text) {
      if (text.startsWith(">")) return matching(commandChoices(), text.slice(1));
      const finder = active().find(({ finder }) => finder && text.startsWith(finder.prefix))?.finder;
      if (finder) return finder.find(text.slice(finder.prefix.length));
      return [...pageChoices(text), ...vaultChoices(text), ...newChoices(text)];
    },
  });
