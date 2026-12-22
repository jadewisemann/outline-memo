import { mount, signal, Storage, Text } from "nsh";
import { Window } from "nsh/desktop";
import { type OpenPage, Vault } from "outline-core";
import { PageEditor } from "./src/PageEditor";

// 마지막으로 보던 Vault와 Page. 메모와 섞이지 않게 Vault 밖에 둔다.
const LAST_VAULT = "lastVault";
const LAST_PAGE = "lastPage";

const opened = signal<{ vault: Vault; page: OpenPage } | null>(null);
const failure = signal<string | null>(null);

async function start() {
  const path = (await Storage.getItem(LAST_VAULT)) ?? Vault.defaultPath();
  const vault = new Vault(path);
  const page = vault.openPage(await Storage.getItem(LAST_PAGE));
  opened.set({ vault, page });
  await Storage.setItem(LAST_VAULT, path);
  await Storage.setItem(LAST_PAGE, page.id);
}

function App() {
  return () => {
    const error = failure();
    if (error) return <Text class="p-4 text-destructive">{`Vault를 열지 못했습니다: ${error}`}</Text>;
    const now = opened();
    return now && <PageEditor vault={now.vault} page={now.page} />;
  };
}

mount(() => <Window id="main" title="outline-memo">{App}</Window>);
start().catch((error) => failure.set(String(error?.message ?? error)));
