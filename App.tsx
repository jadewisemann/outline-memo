import { effect, mount, signal, Storage, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { type OpenPage, Settings, Vault } from "outline-core";
import { appCommands } from "./src/appCommands";
import { bindKeys, keyTable } from "./src/commands";
import { PageEditor } from "./src/PageEditor";
import { openSettings, problems } from "./src/settings";
import { applyTheme } from "./src/theme";
import { Asking, busy, notice, Palettes } from "./src/ui";

// 마지막으로 보던 Vault와 Page. 메모와 섞이지 않게 Vault 밖에 둔다.
const LAST_VAULT = "lastVault";
const LAST_PAGE = "lastPage";
/** 설정 파일의 경로. 없으면 기본 자리를 쓴다. */
const SETTINGS = "settings";

const opened = signal<{ path: string; vault: Vault; page: OpenPage } | null>(null);
const failure = signal<string | null>(null);

async function start() {
  openSettings((await Storage.getItem(SETTINGS)) ?? Settings.defaultPath(), applyTheme);
  const path = (await Storage.getItem(LAST_VAULT)) ?? Vault.defaultPath();
  const vault = new Vault(path);
  const page = vault.openPage(await Storage.getItem(LAST_PAGE));
  opened.set({ path, vault, page });
  await Storage.setItem(LAST_VAULT, path);
  await Storage.setItem(LAST_PAGE, page.id);
}

function Page() {
  return () => {
    const now = opened();
    return now && <PageEditor vault={now.vault} page={now.page} />;
  };
}

/** Vault의 이름은 확장자를 뺀 파일 이름이다. */
const vaultName = (path: string) => path.replace(/^.*\/|\.db$/g, "");

function StatusBar() {
  return (
    <View class="flex-row gap-4 border-t border-border px-3">
      <Text class="text-foreground">{vaultName(opened()?.path ?? "")}</Text>
      <Text class="flex-1 truncate text-destructive">{notice() || problems()[0] || ""}</Text>
    </View>
  );
}

function App() {
  effect(() => {
    if (!busy()) return bindKeys(keyTable(appCommands, undefined));
  });
  return () => {
    const error = failure();
    if (error) return <Text class="p-4 text-destructive">{`Vault를 열지 못했습니다: ${error}`}</Text>;
    return (
      <View class="flex-1 bg-background">
        <Page />
        <Asking />
        <StatusBar />
        <Palettes />
      </View>
    );
  };
}

mount(() => <Window id="main" title="outline-memo">{App}</Window>);
start().catch((error) => failure.set(String(error?.message ?? error)));
