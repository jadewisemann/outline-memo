import { signal, Storage } from "nsh";
import { type OpenPage, Vault } from "outline-core";
import { notice } from "./ui";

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
}

/** 지금 열린 Vault와 Page. 한 번에 하나만 열린다. */
export const workspace = signal<Workspace | null>(null);
/** Page와 Folder의 이름이나 자리가 바뀔 때마다 는다. */
export const revision = signal(0);
export const changed = () => revision.update((n) => n + 1);

const vaultName = (path: string) => path.replace(/^.*\/|\.db$/g, "");

function show(next: Workspace) {
  workspace.set(next);
  changed();
  void Storage.setItem(LAST_VAULT, next.path);
  void Storage.setItem(LAST_PAGE, next.page.id);
}

/** 마지막으로 보던 것을 연다. */
export async function openLast() {
  const path = (await Storage.getItem(LAST_VAULT)) ?? Vault.defaultPath();
  const vault = new Vault(path);
  show({ name: vaultName(path), path, vault, page: vault.openPage(await Storage.getItem(LAST_PAGE)) });
}

export function openPage(id: string) {
  const now = workspace()!;
  notice.set("");
  show({ ...now, page: now.vault.openPage(id) });
}

/** `action`이 할 수 없는 일이면 그 이유를 돌려준다. */
export function attempt(action: () => void): string | null {
  try {
    action();
    return null;
  } catch (error) {
    return String((error as Error).message ?? error);
  }
}
