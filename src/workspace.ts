import { signal, Storage } from "nsh";
import { type OpenPage, Vault } from "outline-core";
import { notice, returnFocusTo } from "./ui";

// 마지막으로 보던 Vault와 Page. 메모와 섞이지 않게 Vault 밖에 둔다.
const LAST_VAULT = "lastVault";
const LAST_PAGE = "lastPage";

export interface Workspace {
  /** Vault의 이름. 확장자를 뺀 파일 이름이다. */
  name: string;
  path: string;
  vault: Vault;
  /** 새로 열 때마다 다른 값이고, 편집기도 새로 만든다. */
  page: OpenPage;
  /** 편집기가 열리면서 포커스를 가져갈지. */
  focus: boolean;
}

/** 지금 열린 Vault와 Page. 한 번에 하나만 열린다. */
export const workspace = signal<Workspace | null>(null);
/** 지금 Page의 ID. 아직 만들지 않은 Page면 `null`. */
export const pageId = signal<string | null>(null);
/** 사이드바에서 커서가 있는 줄의 key. `null`이면 지금 Page의 줄이다. */
export const sidebarAt = signal<string | null>(null);
/** Page와 Folder의 이름이나 자리가 바뀔 때마다 는다. */
export const revision = signal(0);
export const changed = () => revision.update((n) => n + 1);

const vaultName = (path: string) => path.replace(/^.*\/|\.db$/g, "");

function show(next: Workspace) {
  // 새 편집기가 스스로 포커스를 가져간다. 앞서 보던 화면으로 되돌리면 그것을 빼앗는다.
  if (next.focus) returnFocusTo(() => {});
  sidebarAt.set(null);
  workspace.set(next);
  changed();
  void Storage.setItem(LAST_VAULT, next.path);
  pageId.set(next.page.id ?? null);
  if (next.page.id) void Storage.setItem(LAST_PAGE, next.page.id);
}

/** 없던 Page에 내용이 생겨 만들어졌으면 알아챈다. */
export function noticeCreated() {
  const id = workspace()!.vault.pageId();
  if (!id || id === pageId()) return;
  pageId.set(id);
  changed();
  void Storage.setItem(LAST_PAGE, id);
}

/** 마지막으로 보던 것을 연다. */
export async function openLast() {
  const path = (await Storage.getItem(LAST_VAULT)) ?? Vault.defaultPath();
  openVault(path, await Storage.getItem(LAST_PAGE));
}

/** 오래 지운 Page를 비우는 간격(밀리초). */
const PURGE_EVERY = 60 * 60 * 1000;
let purging: number | undefined;

/** `path`의 Vault로 바꾼다. 있던 Vault는 닫힌다. */
function openVault(path: string, page?: string | null) {
  const vault = new Vault(path);
  vault.purge(Date.now());
  clearInterval(purging);
  purging = setInterval(() => {
    vault.purge(Date.now());
    changed();
  }, PURGE_EVERY);
  show({ name: vaultName(path), path, vault, page: vault.openPage(page), focus: true });
}

function open(find: (vault: Vault) => OpenPage, focus = true) {
  const now = workspace()!;
  notice.set("");
  show({ ...now, page: find(now.vault), focus });
}

export const openPage = (id: string) => open((vault) => vault.openPage(id));
/** Page를 열고 그 Block에 커서를 둔다. */
export const openBlock = (page: string, block: string) => open((vault) => vault.openBlock(page, block));
/** 지금 Page를 지웠을 때 남은 Page를 연다. 포커스는 있던 곳에 둔다. */
export const openAny = () => open((vault) => vault.openPage(), false);
/** 이름으로 연다. 없는 Page면 내용을 처음 쓸 때 만들어진다. */
export const openNamed = (name: string) => open((vault) => vault.openNamed(name));

/** `action`이 할 수 없는 일이면 그 이유를 돌려준다. */
export function attempt(action: () => void): string | null {
  try {
    action();
    return null;
  } catch (error) {
    return String((error as Error).message ?? error);
  }
}
