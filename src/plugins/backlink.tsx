import { computed, effect, signal, Text, View, type ViewRef } from "nsh";
import { bindKeys } from "../commands";
import { focusEditor } from "../Sidebar";
import { busy, returnFocusTo } from "../ui";
import { openBlock, revision, workspace } from "../workspace";
import type { Plugin } from ".";

const open = signal(false);
let view: ViewRef | undefined;

/** 펼치면 목록으로 가고, 접으면 편집 화면으로 돌아온다. */
function toggle() {
  open.update((on) => !on);
  if (open()) view?.focus();
  else focusEditor();
}

function Backlinks() {
  const found = computed(() => {
    revision();
    return workspace()?.vault.backlinks() ?? [];
  });
  const focused = signal(false);
  const at = signal(0);
  const cursor = computed(() => Math.max(0, Math.min(at(), found().length - 1)));
  const go = (index: number) => {
    const link = found()[index];
    if (link) openBlock(link.page, link.block);
  };
  effect(() => {
    if (!focused() || busy()) return;
    return bindKeys({
      up: () => at.set(cursor() - 1),
      down: () => at.set(cursor() + 1),
      enter: () => go(cursor()),
      escape: focusEditor,
    });
  });
  return (
    <If when={found().length > 0}>
      <View
        ref={(ref) => {
          view = ref;
        }}
        testID="backlinks"
        class="max-h-1/3 border-t border-border font-mono"
        focusable
        onFocus={() => {
          focused.set(true);
          returnFocusTo(() => view?.focus());
        }}
        onBlur={() => focused.set(false)}
      >
        <View class="px-3" focusable={false} onPress={toggle}>
          <Text class="text-muted-foreground">{`${open() ? "▾" : "▸"} Backlink ${found().length}`}</Text>
        </View>
        <If when={open()}>
          <Each of={found()} key={(link) => link.block}>
            {(link, index) => (
              <View
                class={`flex-row gap-3 px-3 ${focused() && index() === cursor() ? "bg-primary/20" : ""}`}
                focusable={false}
                onPress={() => go(index())}
              >
                <Text class="text-primary">{link().pageName}</Text>
                <Text class="flex-1 truncate text-foreground">{link().text.split("\n")[0]}</Text>
              </View>
            )}
          </Each>
        </If>
      </View>
    </If>
  );
}

export const backlink: Plugin = {
  id: "backlink",
  title: "Backlink",
  on: true,
  appCommands: [{ id: "backlink.toggle", title: "Backlink 펼치고 접기", key: "mod+shift+b", run: toggle }],
  panel: Backlinks,
};
