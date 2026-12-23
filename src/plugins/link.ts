import { openUrl } from "nsh";
import { notice } from "../ui";
import type { Plugin } from ".";

export const link: Plugin = {
  id: "link",
  title: "일반 링크",
  on: true,
  syntax: "link",
  commands: [
    {
      id: "link.follow",
      title: "링크 열기",
      key: "mod+o",
      run({ vault, selections }) {
        const url = vault.linkAt(selections()[selections().length - 1].head);
        if (!url) return false;
        void follow(/^[a-z][a-z0-9+.-]*:/i.test(url) ? url : `https://${url}`);
      },
    },
  ],
};

async function follow(url: string) {
  // `file:`처럼 앱 밖으로 열어 주지 않는 주소는 거절된다.
  const { opened } = await openUrl(url).catch(() => ({ opened: false }));
  notice.set(opened ? "" : `열 수 없는 주소: ${url}`);
}
