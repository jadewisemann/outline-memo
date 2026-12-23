import { computed, effect, List, type ListRef, signal, Text, View } from "nsh";
import type { InputRef } from "nsh";
import { Input } from "nsh/base";
import { bindKeys } from "./commands";

/** 목록에서 고르는 것 하나. */
export interface Choice {
  key: string;
  label: string;
  /** 오른쪽에 흐리게 보이는 글. */
  detail?: string;
  /** 고르면 할 일. 화면을 닫지 않으려면 `"stay"`를 돌려준다. */
  run(): unknown;
}

export interface PaletteSpec {
  id: string;
  placeholder: string;
  query?: string;
  choices(query: string): Choice[];
}

interface PromptSpec {
  title: string;
  value?: string;
  /** 받을 수 없는 값이면 그 이유를 돌려준다. 입력창은 닫히지 않는다. */
  submit(value: string): string | null | undefined | void;
}

const palettes = signal<PaletteSpec[]>([]);
const prompting = signal<PromptSpec | null>(null);
/** 키를 새로 정하는 동안 누른 키를 받는 곳. */
const capturing = signal<((key: string | null) => void) | null>(null);

export const palette = computed(() => palettes().at(-1));
/** 다른 것을 묻고 있는 동안에는 앱의 키를 쓰지 않는다. */
export const busy = () => Boolean(palette() || prompting() || capturing());

/** 상태 표시줄에 보이는 마지막 알림. */
export const notice = signal("");

let refocus = () => {};
/** 묻는 화면이 모두 닫히면 부를, 원래 보던 화면에 포커스를 주는 함수. */
export const returnFocusTo = (focus: () => void) => {
  refocus = focus;
};
const settle = () => {
  if (!busy()) refocus();
};

export function openPalette(spec: PaletteSpec) {
  notice.set("");
  palettes.update((open) => [...open, spec]);
}
export function closePalette() {
  palettes.update((open) => open.slice(0, -1));
  settle();
}
export function ask(spec: PromptSpec) {
  notice.set("");
  prompting.set(spec);
}
/** 다음에 누르는 키 하나를 받는다. `Escape`는 그만둔다는 뜻이라 `null`이다. */
export const captureKey = () =>
  new Promise<string | null>((resolve) =>
    capturing.set((key) => {
      capturing.set(null);
      resolve(key);
      settle();
    }),
  );

/** 화면 가운데에 뜨는 목록. 글을 쓰면 좁혀지고, 위아래로 옮겨 Enter로 고른다. */
function Palette(props: { spec: PaletteSpec }) {
  let input!: InputRef;
  let list: ListRef | undefined;
  const query = signal(props.spec.query ?? "");
  const choices = computed(() => props.spec.choices(query()));
  const at = signal(0);
  const cursor = computed(() => Math.max(0, Math.min(at(), choices().length - 1)));
  const move = (by: number) => () => {
    at.set(Math.max(0, Math.min(cursor() + by, choices().length - 1)));
    list?.scrollToIndex({ index: cursor(), viewPosition: 0.5, animated: false });
  };
  const pick = (index: number) => {
    const choice = choices()[index];
    if (!choice) return;
    at.set(index);
    const open = palettes().length;
    if (choice.run() === "stay") return;
    // 고른 일이 다른 목록을 열었으면 그것은 두고 이 목록만 닫는다.
    palettes.update((all) => all.filter((spec, n) => n >= open || spec !== props.spec));
    settle();
  };
  effect(() => {
    if (prompting() || capturing() || palette() !== props.spec) return;
    input?.focus();
    return bindKeys({
      up: move(-1),
      down: move(1),
      pageup: move(-10),
      pagedown: move(10),
      enter: () => pick(cursor()),
      escape: closePalette,
    });
  });
  return (
    <View class="absolute inset-0 items-center justify-center bg-background/70" onPress={closePalette}>
      <View
        testID={props.spec.id}
        class="h-3/4 w-3/4 max-w-[720px] border border-border bg-background"
        onPress={() => input.focus()}
        focusable={false}
      >
        <Input
          ref={(ref) => {
            input = ref;
          }}
          testID={`${props.spec.id}-query`}
          class="border-b border-border px-3 py-2 text-foreground"
          placeholder={props.spec.placeholder}
          defaultValue={props.spec.query}
          submitBehavior="submit"
          autoFocus
          onChange={({ value }) => {
            query.set(value);
            at.set(0);
          }}
        />
        <List
          ref={(ref) => {
            list = ref;
          }}
          class="flex-1"
          each={choices()}
          keyExtractor={(choice) => choice.key}
          empty={() => <Text class="px-3 py-2 text-muted-foreground">없음</Text>}
        >
          {(choice, index) => (
            <View
              class={`flex-row justify-between gap-4 px-3 py-1 ${index() === cursor() ? "bg-primary/20" : ""}`}
              accessibilityState={{ selected: index() === cursor() }}
              focusable={false}
              onPress={() => pick(index())}
            >
              <Text class="shrink truncate text-foreground">
                {choice().label}
              </Text>
              <Text class="truncate text-muted-foreground">
                {choice().detail ?? ""}
              </Text>
            </View>
          )}
        </List>
      </View>
    </View>
  );
}

/** 열려 있는 목록들. 나중에 연 것을 닫으면 앞의 목록이 보던 그대로 나온다. */
export function Palettes() {
  return <Each of={palettes()}>{(spec) => <Palette spec={spec()} />}</Each>;
}

/** 상태 표시줄 위에 뜨는 한 줄 입력창. */
function Prompt(props: { spec: PromptSpec }) {
  let value = props.spec.value ?? "";
  const reason = signal("");
  const close = () => {
    prompting.set(null);
    settle();
  };
  const submit = () => {
    const refused = props.spec.submit(value);
    if (refused) return reason.set(refused);
    // 받은 일이 이어서 다른 것을 물을 수 있다.
    if (prompting() === props.spec) close();
  };
  effect(() => bindKeys({ enter: submit, escape: close }));
  return (
    <View class="flex-row gap-2 border-t border-border bg-background px-3 py-1">
      <Text class="text-primary">{`${props.spec.title}:`}</Text>
      <Input
        testID="prompt"
        class="flex-1 text-foreground"
        defaultValue={props.spec.value}
        autoFocus
        selectTextOnFocus
        submitBehavior="submit"
        onChange={(event) => {
          value = event.value;
          reason.set("");
        }}
      />
      <Text class="text-destructive">{reason()}</Text>
    </View>
  );
}

/** 글자를 쓰지 않아서 혼자서도 단축키가 되는 키. */
const NAMED_KEYS =
  "enter tab backspace delete up down left right home end pageup pagedown f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12";
/** `mod`나 `alt`, `ctrl`과 함께 눌러야 하는 키. */
const CHARACTERS = "abcdefghijklmnopqrstuvwxyz0123456789`[];',./\\";

const MODIFIERS = ["mod", "ctrl", "alt", "shift"];

/** 단축키로 쓸 수 있는 모든 키. */
function* possibleKeys() {
  for (let held = 0; held < 1 << MODIFIERS.length; held++) {
    const modifiers = MODIFIERS.filter((_, n) => held & (1 << n));
    const types = modifiers.every((modifier) => modifier === "shift");
    for (const key of [...NAMED_KEYS.split(" "), ...(types ? [] : [...CHARACTERS, "space", "plus", "minus"])])
      yield [...modifiers, key].join("+");
  }
}

/** 새 키를 기다리는 줄. */
function Capture(props: { done: (key: string | null) => void }) {
  effect(() => {
    const unbind = [bindKeys({ escape: () => props.done(null) })];
    for (const key of possibleKeys()) {
      try {
        unbind.push(bindKeys({ [key]: () => props.done(key) }));
      } catch {
        // 운영체제가 쓰는 키다.
      }
    }
    return () => {
      for (const off of unbind) off();
    };
  });
  return <Text class="border-t border-border px-3 py-1 text-primary">새 키를 누르세요 (Escape: 취소)</Text>;
}

/** 지금 묻고 있는 것. 상태 표시줄 바로 위에 놓는다. */
export function Asking() {
  return () => {
    const done = capturing();
    if (done) return <Capture done={done} />;
    const spec = prompting();
    return spec && <Prompt spec={spec} />;
  };
}
