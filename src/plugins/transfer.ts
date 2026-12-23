import { ask, notice } from "../ui";
import { attempt, changed, workspace } from "../workspace";
import type { Plugin } from ".";

export const transfer: Plugin = {
  id: "transfer",
  title: "가져오기와 내보내기",
  on: true,
  appCommands: [
    {
      id: "transfer.export",
      title: "모든 Page를 .md 파일로 내보내기",
      key: "",
      run: () =>
        ask({
          title: "내보낼 빈 폴더",
          value: `~/Documents/${workspace()!.name}`,
          submit: (path) =>
            attempt(() => {
              const count = workspace()!.vault.exportTo(path);
              notice.set(`Page ${count}개를 내보냄`);
            }),
        }),
    },
    {
      id: "transfer.import",
      title: ".md 파일을 Page로 가져오기",
      key: "",
      run: () =>
        ask({
          title: "가져올 폴더",
          value: "~/Documents/",
          submit: (path) =>
            attempt(() => {
              const count = workspace()!.vault.importFrom(path);
              changed();
              notice.set(`Page ${count}개를 가져옴`);
            }),
        }),
    },
  ],
};
