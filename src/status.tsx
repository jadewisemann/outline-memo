import { signal, Text, View } from "nsh";
import type { EditorPosition } from "nsh/base";
import { allProblems } from "./settingsScreen";
import { theme } from "./theme";
import { notice } from "./ui";

export const caret = signal<EditorPosition>({ line: 0, column: 0 });
/** Block Selection으로 고른 Block의 수. */
export const pickedBlocks = signal(0);

/** 창 맨 아래의 한 줄. 알림은 상태 표시줄을 꺼도 보인다. */
export function StatusBar(props: { vault: string; page: string }) {
  const message = () => notice() || allProblems()[0] || "";
  return (
    <If when={theme().statusBar || message()}>
      <View class="flex-row gap-4 border-t border-border px-3 font-mono">
        <If when={theme().statusBar}>
          <Text class="text-primary">{props.vault}</Text>
          <Text class="truncate text-foreground">{props.page}</Text>
          <Text class="text-muted-foreground">{`${caret().line + 1}:${caret().column + 1}`}</Text>
          <Text class="text-muted-foreground">{pickedBlocks() > 0 ? `Block ${pickedBlocks()}개` : ""}</Text>
        </If>
        <Text class="flex-1 truncate text-destructive">{message()}</Text>
      </View>
    </If>
  );
}
