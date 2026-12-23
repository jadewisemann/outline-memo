import type { Plugin } from ".";

export const task: Plugin = {
  id: "task",
  title: "할 일 체크박스",
  on: true,
  syntax: "task",
  commands: [
    {
      id: "task.toggle",
      title: "할 일로 만들기와 완료 바꾸기",
      key: "mod+enter",
      run: (page) => page.apply(page.vault.toggleTask(page.selections())),
    },
  ],
};
