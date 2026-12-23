import { ask } from "./ui";
import { attempt, changed, openPage, workspace } from "./workspace";

export const newPage = () =>
  ask({
    title: "새 Page 이름",
    submit: (name) => attempt(() => openPage(workspace()!.vault.createPage(name))),
  });

export const renamePage = (id: string, name: string) =>
  ask({
    title: "Page 이름",
    value: name,
    submit: (next) =>
      attempt(() => {
        workspace()!.vault.renamePage(id, next);
        changed();
      }),
  });
