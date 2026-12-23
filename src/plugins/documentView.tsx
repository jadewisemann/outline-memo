import { DocumentView } from "../DocumentView";
import { openPage, pageId, workspace } from "../workspace";
import type { Plugin } from ".";

const ID = "document_view";

const shown = () => {
  const now = workspace();
  return !!now?.page.id && now.vault.data(ID, now.page.id, "on") === "true";
};

export const documentView: Plugin = {
  id: ID,
  title: "Document View",
  on: true,
  appCommands: [
    {
      id: "document_view.toggle",
      title: "문단처럼 보기",
      key: "mod+shift+d",
      run() {
        const id = pageId();
        if (!id) return;
        const { vault } = workspace()!;
        vault.setData(ID, id, "on", vault.data(ID, id, "on") ? null : "true");
        openPage(id);
      },
    },
  ],
  view: { shown, render: (now) => <DocumentView vault={now.vault} page={now.page} /> },
};
