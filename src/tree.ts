import { computed } from "nsh";
import type { Place, SidebarRow } from "outline-core";
import { matching } from "./settingsScreen";
import { ask, notice, openPalette } from "./ui";
import { attempt, changed, openAny, openPage, pageId, revision, sidebarAt, workspace } from "./workspace";

const ROOT = "root";

export const rows = computed(() => {
  revision();
  return workspace()?.vault.rows() ?? [];
});

export const cursor = computed(() => {
  const found = rows().findIndex((row) => row.key === sidebarAt());
  return found >= 0 ? found : rows().findIndex((row) => row.id === pageId());
});
export const current = (): SidebarRow | undefined => rows()[cursor()];

export function moveTo(index: number) {
  sidebarAt.set(rows()[Math.max(0, Math.min(index, rows().length - 1))]?.key ?? null);
}
const moveToId = (id: string) => sidebarAt.set(rows().find((row) => row.id === id)?.key ?? null);

/** 새 항목이 들어갈 자리. 펼친 Folder에 커서가 있으면 그 안이다. */
export function here(): Place {
  const row = current();
  if (!row) return { folder: ROOT };
  return row.kind === "folder" && row.open ? { folder: row.id } : row.place;
}

const vault = () => workspace()!.vault;

/** Vault를 고치고 화면에 반영한다. 할 수 없으면 이유를 알린다. */
function act(action: () => void) {
  notice.set(attempt(action) ?? "");
  changed();
}

export const newPage = () =>
  ask({
    title: "새 Page 이름",
    submit: (name) =>
      attempt(() => {
        const id = vault().createPage(name, here());
        openPage(id);
        moveToId(id);
      }),
  });

export const newFolder = () =>
  ask({
    title: "새 Folder 이름",
    submit: (name) =>
      attempt(() => {
        const id = vault().createFolder(name, here());
        changed();
        moveToId(id);
      }),
  });

export const newSection = () =>
  ask({
    title: "새 Section 이름",
    submit: (name) =>
      attempt(() => {
        const id = vault().createSection(name, here().folder);
        changed();
        moveToId(id);
      }),
  });

const TITLES = { page: "Page", folder: "Folder", section: "Section" };

export const rename = ({ kind, id, name }: Pick<SidebarRow, "kind" | "id" | "name">) =>
  ask({
    title: `${TITLES[kind]} 이름`,
    value: name,
    submit: (next) =>
      attempt(() => {
        // 지금 Page의 링크도 바뀌었으면 편집기를 새 내용으로 다시 연다.
        if (vault().rename(kind, id, next)) openPage(pageId()!);
        else changed();
      }),
  });

/** Page는 휴지통으로 옮기고, Folder와 Section은 안의 것을 꺼내고 지운다. */
export const remove = ({ kind, id, name }: Pick<SidebarRow, "kind" | "id" | "name">) => {
  const index = cursor();
  if (kind !== "page") act(() => vault().deleteGroup(kind, id));
  else {
    act(() => vault().trash(id, Date.now()));
    if (id === pageId()) openAny();
    notice.set(`'${name}'을 휴지통으로 옮김`);
  }
  moveTo(index);
};

const DAY = 24 * 60 * 60 * 1000;

/** 휴지통. 고르면 되살린다. */
export const openTrash = () =>
  openPalette({
    id: "trash",
    placeholder: "휴지통에서 되살릴 Page",
    choices(query) {
      revision();
      return matching(
        vault()
          .trashed()
          .map(({ id, name, expiresAt }) => ({
            key: id,
            label: name,
            detail: `${Math.ceil((expiresAt - Date.now()) / DAY)}일 뒤 영구 삭제`,
            run() {
              act(() => vault().restore(id));
              return "stay";
            },
          })),
        query,
      );
    },
  });

export const shift = (down: boolean) => {
  const row = current();
  if (!row) return;
  sidebarAt.set(row.key);
  act(() => vault().shift(row.key, down));
};

export const toggleSort = () => {
  const { folder } = here();
  const on = !vault().sortedByName(folder);
  act(() => vault().sortByName(folder, on));
  notice.set(on ? "이름순으로 정렬" : "직접 정한 순서로 정렬");
};

export const setOpen = (row: SidebarRow, open: boolean) => {
  sidebarAt.set(row.key);
  act(() => vault().setOpen(row.id, open));
};

/** Page를 넣을 Folder들, 또는 Folder를 옮길 곳을 고른다. */
export function chooseFolder(target: Pick<SidebarRow, "kind" | "id" | "name">) {
  const { kind, id, name } = target;
  if (kind === "section") return;
  openPalette({
    id: "folders",
    placeholder: kind === "page" ? `'${name}'을 넣을 Folder` : `'${name}'을 옮길 곳`,
    choices(query) {
      revision();
      const folders = vault().folders();
      if (kind === "folder") {
        const places = [{ id: ROOT, path: ["루트"] }, ...folders.filter((folder) => folder.id !== id)];
        return matching(
          places.map((place) => ({
            key: place.id,
            label: place.path.join(" / "),
            run: () => act(() => vault().moveFolder(id, place.id)),
          })),
          query,
        );
      }
      const inside = vault().foldersOf(id);
      return matching(
        folders.map((folder) => {
          const on = inside.includes(folder.id);
          return {
            key: folder.id,
            label: `${on ? "[x]" : "[ ]"} ${folder.path.join(" / ")}`,
            run() {
              act(() => vault().setInFolder(id, folder.id, !on));
              return "stay";
            },
          };
        }),
        query,
      );
    },
  });
}
