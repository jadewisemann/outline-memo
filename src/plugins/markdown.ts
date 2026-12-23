import type { Plugin } from ".";

export const markdown: Plugin = {
  id: "markdown",
  title: "마크다운 서식",
  on: true,
  syntax: "markdown",
  commands: [
    {
      id: "markdown.bold",
      title: "굵게",
      key: "mod+b",
      run: (page) => page.apply(page.vault.wrap("**", page.selections())),
    },
    {
      id: "markdown.italic",
      title: "기울임",
      key: "mod+i",
      run: (page) => page.apply(page.vault.wrap("_", page.selections())),
    },
  ],
};
