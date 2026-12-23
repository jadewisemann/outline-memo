import { computed, effect, mount, signal, Storage, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Settings } from "outline-core";
import { appCommands } from "./src/appCommands";
import { bindKeys, keyTable } from "./src/commands";
import { PageEditor } from "./src/PageEditor";
import { active } from "./src/plugins";
import { Sidebar } from "./src/Sidebar";
import { openSettings } from "./src/settings";
import { StatusBar } from "./src/status";
import { applyTheme } from "./src/theme";
import { Asking, busy, Palettes } from "./src/ui";
import { openLast, revision, workspace } from "./src/workspace";

/** 설정 파일의 경로. 없으면 기본 자리를 쓴다. */
const SETTINGS = "settings";

const failure = signal<string | null>(null);

async function start() {
  openSettings((await Storage.getItem(SETTINGS)) ?? Settings.defaultPath(), applyTheme);
  await openLast();
  setInterval(() => {
    for (const { tick } of active()) tick?.();
  }, 1000);
}

function Page() {
  const view = computed(() => active().find(({ view }) => view?.shown())?.view);
  return () => {
    const now = workspace();
    const instead = view();
    if (now && instead) return instead.render(now);
    return now && <PageEditor vault={now.vault} page={now.page} />;
  };
}

/** 지금 Page의 이름. 이름을 바꿔도 편집기를 새로 만들지 않도록 따로 읽는다. */
const pageName = () => {
  revision();
  return workspace()?.vault.pageName() ?? "";
};

function App() {
  effect(() => {
    if (!busy() && workspace()) return bindKeys(keyTable(appCommands(), undefined));
  });
  return () => {
    const error = failure();
    if (error) return <Text class="p-4 text-destructive">{`Vault를 열지 못했습니다: ${error}`}</Text>;
    return (
      <View class="flex-1 bg-background font-mono">
        <View class="flex-1 flex-row">
          <Sidebar />
          <View class="flex-1">
            <Page />
            <Each of={active().flatMap(({ panel }) => panel ?? [])}>{(panel) => panel()()}</Each>
          </View>
        </View>
        <Asking />
        <StatusBar vault={workspace()?.name ?? ""} page={pageName()} />
        <Palettes />
      </View>
    );
  };
}

mount(() => <Window id="main" title="outline-memo">{App}</Window>);
start().catch((error) => failure.set(String(error?.message ?? error)));
