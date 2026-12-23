import { openNamed } from "../workspace";
import type { Plugin } from ".";

export const pageLink: Plugin = {
  id: "page_link",
  title: "Page Link",
  on: true,
  syntax: "pageLink",
  commands: [
    {
      id: "page_link.follow",
      title: "Page Link 따라가기",
      key: "mod+o",
      run({ vault, selections }) {
        const name = vault.pageLinkAt(selections()[selections().length - 1].head);
        if (!name) return false;
        openNamed(name);
      },
    },
  ],
};
