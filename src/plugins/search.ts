import { openSwitcher } from "../switcher";
import { openBlock, workspace } from "../workspace";
import type { Plugin } from ".";

const PREFIX = "/";

export const search: Plugin = {
  id: "search",
  title: "전체 검색",
  on: true,
  appCommands: [
    { id: "search.open", title: "Vault 전체에서 글자 찾기", key: "mod+shift+f", run: () => openSwitcher(PREFIX) },
  ],
  finder: {
    prefix: PREFIX,
    title: "글자",
    find: (query) =>
      workspace()!
        .vault.search(query)
        .map(({ page, pageName, block, text }) => ({
          key: block,
          label: text,
          detail: pageName,
          run: () => openBlock(page, block),
        })),
  },
};
