import { attempt, changed, openNamed, workspace } from "../workspace";
import { notice } from "../ui";
import type { Plugin } from ".";

/** Journal Page를 모아 두는 Folder. */
const FOLDER = "저널";

/** 이 기기의 시간대로 오늘. `2026-12-23` 모양이다. */
function today() {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

/** 이미 만들어 본 Vault와 날짜. 그날 지운 것을 바로 다시 만들지 않는다. */
let made = "";

function make() {
  const { vault } = workspace()!;
  const failed = attempt(() => vault.createPageIn(today(), [FOLDER]));
  if (failed) notice.set(failed);
  changed();
}

export const journal: Plugin = {
  id: "journal",
  title: "저널",
  on: false,
  tick() {
    const now = `${workspace()!.path} ${today()}`;
    if (made === now) return;
    made = now;
    make();
  },
  appCommands: [
    {
      id: "journal.today",
      title: "오늘의 Journal Page",
      key: "mod+j",
      run() {
        make();
        openNamed(today());
      },
    },
  ],
};
