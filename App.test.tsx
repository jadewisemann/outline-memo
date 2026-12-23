import { type App, expect, open, test } from "nsh/test";
import { Settings, Vault } from "outline-core";

let count = 0;
/** 이 테스트만 쓰는 Vault 파일. */
const newVault = () => `.nsh/test-vaults/${Date.now()}-${count++}.db`;

/** Vault마다 따로 쓰는 설정 파일. 사용자의 설정을 읽거나 바꾸지 않게 한다. */
const settingsOf = (vault: string) => vault.replace(/\.db$/, ".toml");

async function openVault(lastVault: string, lastPage?: string) {
  const storage: Record<string, string> = { lastVault, settings: settingsOf(lastVault), ...(lastPage && { lastPage }) };
  const app = await open("./App.tsx", { platform: "macos", storage, clock: {} });
  await app.setViewport(1280, 800);
  await app.waitFor("id:page");
  await app.keyboard.press("cmd+right");
  for (const _ of lines(app)) await app.keyboard.press("down");
  await app.keyboard.press("cmd+right");
  return app;
}
/** `body`가 이미 저장된 Vault를 연다. */
async function openWith(body: string) {
  const path = newVault();
  const vault = new Vault(path);
  vault.openPage();
  vault.edit(body);
  return { app: await openVault(path), path };
}
/** 앱 밖에서 설정 파일을 고치고, 앱이 알아챌 때까지 기다린다. */
async function configure(app: App, path: string, keys: string[], value?: unknown) {
  new Settings(settingsOf(path)).set(keys, JSON.stringify(value));
  await app.clock?.runFor(1000);
}
const saved = (path: string) => new Vault(path).openPage().text;
/** 편집기에 보이는 줄. 화면의 글은 사이드바, 편집기, 상태 표시줄 순서로 놓이고, 상태 표시줄은
 * Vault 이름으로 시작한다. */
function lines(app: App) {
  const texts = app.texts();
  const vault = app.storage().lastVault.replace(/^.*\/|\.db$/g, "");
  const shown = texts.slice(app.count("id:sidebar-row"), texts.lastIndexOf(vault));
  const panel = shown.findIndex((text) => /^[▸▾] Backlink \d+$/.test(text));
  return panel < 0 ? shown : shown.slice(0, panel);
}
/** 접힌 줄과 접기 표시를 뺀, 보이는 줄. */
const shown = (app: App) => lines(app).filter((t) => !/^[\s⋯⌄›]*$/.test(t)).map((t) => t.replace(/ ⋯ ?$/, ""));

test("새 Vault는 빈 Block 하나로 시작한다", async () => {
  const app = await openVault(newVault());
  expect(lines(app)).toEqual(["- "]);
});

test("Enter로 같은 깊이에 새 Block을 만든다", async () => {
  const { app, path } = await openWith("- 하나\n  - 둘");
  await app.keyboard.press("enter");
  await app.type("id:page", "셋");
  expect(lines(app)).toEqual(["- 하나", "  - 둘", "  - 셋"]);
  expect(saved(path)).toBe("- 하나\n  - 둘\n  - 셋");
});

test("Block 가운데에서 Enter를 누르면 둘로 나뉜다", async () => {
  const { app } = await openWith("- 가나");
  await app.keyboard.press("left");
  await app.keyboard.press("enter");
  expect(lines(app)).toEqual(["- 가", "- 나"]);
});

test("줄 맨 앞에서 Enter를 누르면 위에 빈 Block이 생긴다", async () => {
  const { app } = await openWith("- 가\n- 나");
  await app.keyboard.press("cmd+left");
  await app.keyboard.press("cmd+left");
  await app.keyboard.press("enter");
  expect(lines(app)).toEqual(["- 가", "- ", "- 나"]);
});

test("Enter 한 번은 실행 취소 한 번으로 되돌아간다", async () => {
  const { app } = await openWith("- 하나");
  await app.keyboard.press("enter");
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(["- 하나"]);
});

test("문장 부호 뒤에서도 Enter만 실행 취소된다", async () => {
  const { app } = await openWith("- ");
  await app.type("id:page", "끝.");
  await app.keyboard.press("enter");
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(["- 끝."]);
});

// macOS에서 한글을 조합하는 중에 누른 Enter는 키 등록을 거치지 않고 글자로 들어온다.
test("입력기를 거쳐 들어온 줄바꿈도 새 Block이 된다", async () => {
  const { app, path } = await openWith("- 하나\n  - ");
  await app.type("id:page", "한글\n");
  await app.type("id:page", "다음");
  expect(lines(app)).toEqual(["- 하나", "  - 한글", "  - 다음"]);
  expect(saved(path)).toBe("- 하나\n  - 한글\n  - 다음");
});

test("입력기를 거친 줄바꿈도 실행 취소 한 번으로 되돌아간다", async () => {
  const { app, path } = await openWith("- 하나");
  await app.type("id:page", "\n");
  expect(lines(app)).toEqual(["- 하나", "- "]);
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(["- 하나"]);
  await app.keyboard.press("mod+shift+z");
  expect(lines(app)).toEqual(["- 하나", "- "]);
  expect(saved(path)).toBe("- 하나\n- ");
});

test("문장 부호 뒤에 입력기로 들어온 줄바꿈도 글자를 지우지 않는다", async () => {
  const { app, path } = await openWith("- ");
  await app.type("id:page", "끝.\n");
  expect(lines(app)).toEqual(["- 끝.", "- "]);
  expect(saved(path)).toBe("- 끝.\n- ");
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(["- 끝."]);
  expect(saved(path)).toBe("- 끝.");
});

test("줄바꿈으로 끝나는 글을 붙여 넣어도 내용이 남는다", async () => {
  const path = newVault();
  const app = await openVault(path);
  await app.type("id:page", "가");
  await app.paste("id:page", { text: "abc\n" });
  expect(lines(app)).toEqual(["- 가abc", "- "]);
  expect(saved(path)).toBe("- 가abc\n- ");
});

test("실행 취소로 돌아온 줄바꿈은 새 Block으로 바꾸지 않는다", async () => {
  const { app, path } = await openWith("- 가\n  나");
  for (const key of ["left", "shift+left", "shift+left", "backspace", "backspace"]) await app.keyboard.press(key);
  expect(lines(app)).toEqual(["- 가나"]);
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(["- 가", "나"]);
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(["- 가", "  나"]);
  // 되돌릴 것이 없는 실행 취소 뒤에도 입력기의 Enter는 새 Block이 된다.
  await app.keyboard.press("mod+z");
  await app.keyboard.press("down");
  await app.keyboard.press("down");
  await app.type("id:page", "\n");
  expect(lines(app)).toEqual(["- 가", "  나", "- "]);
  expect(saved(path)).toBe("- 가\n  나\n- ");
});

test("Shift+Enter로 Block 하나에 여러 줄을 쓴다", async () => {
  const { app, path } = await openWith("- 하나\n  - 둘");
  await app.keyboard.press("shift+enter");
  await app.type("id:page", "둘째 줄");
  await app.keyboard.press("enter");
  await app.type("id:page", "셋");
  expect(lines(app)).toEqual(["- 하나", "  - 둘", "    둘째 줄", "  - 셋"]);
  expect(saved(path)).toBe("- 하나\n  - 둘\n    둘째 줄\n  - 셋");
});

test("Tab과 Shift+Tab이 자식과 함께 들여쓰고 내어쓴다", async () => {
  const before = ["- 하나", "- 둘", "  - 자식"];
  const { app, path } = await openWith(before.join("\n"));
  await app.keyboard.press("up");
  await app.keyboard.press("tab");
  const indented = ["- 하나", "  - 둘", "    - 자식"];
  expect(lines(app)).toEqual(indented);
  expect(saved(path)).toBe(indented.join("\n"));
  await app.keyboard.press("shift+tab");
  expect(lines(app)).toEqual(before);
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(indented);
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(before);
  expect(saved(path)).toBe(before.join("\n"));
});

test("들여쓸 수 없으면 Tab은 아무것도 바꾸지 않는다", async () => {
  const { app } = await openWith("- 하나");
  await app.keyboard.press("tab");
  expect(lines(app)).toEqual(["- 하나"]);
});

test("Alt+Shift+위아래가 자식과 함께 Block을 옮기고 커서가 따라간다", async () => {
  const before = ["- 하나", "  - 자식", "- 둘", "  - 자식"];
  const { app, path } = await openWith(before.join("\n"));
  await app.keyboard.press("up");
  await app.keyboard.press("alt+shift+up");
  await app.type("id:page", "!");
  const moved = ["- 둘!", "  - 자식", "- 하나", "  - 자식"];
  expect(lines(app)).toEqual(moved);
  await app.keyboard.press("alt+shift+down");
  expect(lines(app)).toEqual(["- 하나", "  - 자식", "- 둘!", "  - 자식"]);
  await app.keyboard.press("mod+z");
  expect(lines(app)).toEqual(moved);
  expect(saved(path)).toBe(moved.join("\n"));
});

test("이어서 누른 키도 차례대로 적용된다", async () => {
  const { app, path } = await openWith("- 하나\n- 둘\n- 셋");
  await app.keyboard.press("tab");
  await app.keyboard.press("alt+shift+up");
  await app.keyboard.press("shift+tab");
  await app.keyboard.press("alt+shift+up");
  await app.keyboard.press("enter");
  await app.type("id:page", "넷");
  const after = ["- 하나", "- 셋", "- 넷", "- 둘"];
  expect(lines(app)).toEqual(after);
  expect(saved(path)).toBe(after.join("\n"));
});

// Vault를 미리 채우지 않으므로 `--target macos`에서도 돈다.
test("빈 Page에서 키만으로 구조를 만들고 다시 연다", async () => {
  const path = newVault();
  const app = await openVault(path);
  await app.type("id:page", "one");
  await app.keyboard.press("enter");
  await app.type("id:page", "two");
  await app.keyboard.press("tab");
  await app.keyboard.press("shift+enter");
  await app.type("id:page", "more");
  await app.keyboard.press("enter");
  await app.type("id:page", "three");
  await app.waitFor("text:  - three");
  await app.keyboard.press("alt+shift+up");
  await app.keyboard.press("shift+tab");
  await app.waitFor("text:- three");
  const after = ["- one", "- three", "  - two", "    more"];
  expect(lines(app)).toEqual(after);
  await app.keyboard.press("mod+z");
  await app.waitFor("text:  - three");
  await app.keyboard.press("mod+shift+z");
  await app.waitFor("text:- three");
  expect(lines(await openVault(path))).toEqual(after);
});

test("Cmd+위로 자식을 접고 Cmd+아래로 펼치며, 다시 열어도 유지된다", async () => {
  const { app, path } = await openWith("- 가\n  둘째 줄\n  - 자식\n    - 손자\n- 나");
  for (let n = 0; n < 4; n++) await app.keyboard.press("up");
  await app.keyboard.press("mod+up");
  const folded = ["- 가", "  둘째 줄", "- 나"];
  expect(shown(app)).toEqual(folded);
  const again = await openVault(path);
  expect(shown(again)).toEqual(folded);
  await again.keyboard.press("up");
  await again.keyboard.press("mod+down");
  expect(shown(again)).toEqual(["- 가", "  둘째 줄", "  - 자식", "    - 손자", "- 나"]);
  expect(saved(path)).toBe("- 가\n  둘째 줄\n  - 자식\n    - 손자\n- 나");
});

test("접힌 Block을 고치거나 옮겨도 접힌 채로 남는다", async () => {
  const { app, path } = await openWith("- 가\n- 나\n  - 자식");
  await app.keyboard.press("up");
  await app.keyboard.press("mod+up");
  await app.type("id:page", "!");
  expect(shown(app)).toEqual(["- 가", "- 나!"]);
  await app.keyboard.press("alt+shift+up");
  expect(shown(app)).toEqual(["- 나!", "- 가"]);
  await app.keyboard.press("mod+z");
  expect(shown(app)).toEqual(["- 가", "- 나!"]);
  await app.keyboard.press("enter");
  await app.type("id:page", "다");
  expect(shown(app)).toEqual(["- 가", "- 나!", "- 다"]);
  expect(saved(path)).toBe("- 가\n- 나!\n  - 자식\n- 다");
  expect(shown(await openVault(path))).toEqual(["- 가", "- 나!", "- 다"]);
});

test("접힌 Block의 자식이 되면 펼쳐진다", async () => {
  const { app } = await openWith("- 가\n  - 자식\n- 나");
  await app.keyboard.press("up");
  await app.keyboard.press("up");
  await app.keyboard.press("mod+up");
  await app.keyboard.press("down");
  await app.keyboard.press("tab");
  await app.type("id:page", "!");
  expect(shown(app)).toEqual(["- 가", "  - 자식", "  - 나!"]);
});

async function press(app: App, ...keys: string[]) {
  for (const key of keys) await app.keyboard.press(key);
}

test("Block 안에서는 글자 단위로 선택하고, 경계를 넘으면 Block 전체를 고른다", async () => {
  const { app, path } = await openWith("- 가나\n  둘째\n- 다라\n- 마");
  await press(app, "up", "up", "shift+up");
  await app.type("id:page", "X"); // Block 안이므로 고른 글자만 바뀐다
  expect(lines(app)).toEqual(["- 가X째", "- 다라", "- 마"]);
  await press(app, "shift+down");
  await app.type("id:page", "Y"); // 경계를 넘었으므로 Block 두 개가 바뀐다
  expect(lines(app)).toEqual(["- Y", "- 마"]);
  expect(saved(path)).toBe("- Y\n- 마");
});

test("Block Selection을 한 Block씩 늘리고 줄이며, Escape로 푼다", async () => {
  const { app } = await openWith("- 가\n- 나\n- 다\n- 라");
  await press(app, "up", "up", "up", "shift+down", "shift+down", "shift+up", "alt+shift+down");
  expect(lines(app)).toEqual(["- 다", "- 가", "- 나", "- 라"]);
  await press(app, "escape");
  await app.type("id:page", "!");
  expect(lines(app)).toEqual(["- 다", "- 가", "- 나!", "- 라"]);
});

test("고른 Block을 한꺼번에 들여쓰고 지운다", async () => {
  const before = ["- 가", "- 나", "- 다", "  - 자식", "- 라"];
  const { app, path } = await openWith(before.join("\n"));
  await press(app, "up", "up", "up", "shift+down", "tab");
  const indented = ["- 가", "  - 나", "  - 다", "    - 자식", "- 라"];
  expect(lines(app)).toEqual(indented);
  await press(app, "backspace");
  expect(lines(app)).toEqual(["- 가", "- 라"]);
  expect(saved(path)).toBe("- 가\n- 라");
  await press(app, "mod+z");
  expect(lines(app)).toEqual(indented);
});

test("고른 Block을 잘라 다른 곳에 붙인다", async () => {
  const { app, path } = await openWith("- 가\n- 나\n  - 자식\n- 다\n  - 라");
  await press(app, "up", "up", "up", "shift+down", "mod+x");
  expect(lines(app)).toEqual(["- 가", "- 다", "  - 라"]);
  expect(app.clipboard()).toBe("- 나\n  - 자식");
  await press(app, "down", "down", "mod+v");
  await app.type("id:page", "!");
  const after = ["- 가", "- 다", "  - 라", "  - 나", "    - 자식!"];
  expect(lines(app)).toEqual(after);
  expect(saved(path)).toBe(after.join("\n"));
  await press(app, "mod+z", "mod+z");
  expect(lines(app)).toEqual(["- 가", "- 다", "  - 라"]);
});

test("Block 맨 앞에서 Backspace를 누르면 앞 Block과 합쳐진다", async () => {
  const { app, path } = await openWith("- 가\n- 나");
  await press(app, "left", "backspace");
  expect(lines(app)).toEqual(["- 가나"]);
  await press(app, "mod+z");
  expect(lines(app)).toEqual(["- 가", "- 나"]);
  await press(app, "up", "cmd+left", "right", "right", "backspace");
  expect(lines(app)).toEqual(["- 가", "- 나"]); // 첫 Block 앞에는 합칠 것이 없다
  await press(app, "right", "backspace", "backspace");
  expect(saved(path)).toBe("- \n- 나");
});

test("한 줄짜리 글은 커서 자리에 붙는다", async () => {
  const { app } = await openWith("- 가");
  await press(app, "shift+left", "mod+c", "right", "mod+v", "mod+v");
  expect(lines(app)).toEqual(["- 가가가"]);
});

test("서식을 입혀도 Marker가 그대로 남고, 커서가 오가도 모양이 바뀌지 않는다", async () => {
  const body = ["- # 하나", "- ### 셋", "- 앞 **굵게** _기울임_ ~~취소~~ `코드`"];
  const { app } = await openWith(body.join("\n"));
  expect(lines(app)).toEqual(body);
  const style = (text: string) => app.spanStyle(`text:${text}`);
  const look = () => ["하나", "셋", "앞", "굵게", "기울임", "취소", "코드", "# 하나", "**굵게"].map(style);
  const before = look();
  const [one, three, plain, bold, italic, strike, code, hash, stars] = before;
  expect(one.fontSize).toBeGreaterThan(three.fontSize);
  expect(three.fontSize).toBeGreaterThan(plain.fontSize);
  expect(hash.fontSize).toBe(one.fontSize);
  expect(one.color === three.color).toBe(false);
  expect(bold.fontWeight).toBeGreaterThan(plain.fontWeight);
  expect(italic.italic).toBe(true);
  expect(strike.lineThrough).toBe(true);
  expect(code.color === plain.color).toBe(false);
  expect(stars.color === bold.color).toBe(false); // Marker는 옅다
  for (const key of ["up", "up"]) {
    await press(app, key);
    expect(look()).toEqual(before);
  }
});

test("고른 글자를 단축키로 굵게 하고 다시 푼다", async () => {
  const { app, path } = await openWith("- 가나");
  await press(app, "shift+left", "mod+b");
  expect(saved(path)).toBe("- 가**나**");
  await press(app, "mod+b", "mod+i");
  expect(lines(app)).toEqual(["- 가_나_"]);
});

test("설정 파일에서 Plugin을 끄면 앱을 다시 켜지 않아도 서식과 단축키가 사라진다", async () => {
  const { app, path } = await openWith("- **가**");
  const color = () => app.spanStyle("text:**가").color;
  const marker = color();
  await configure(app, path, ["plugins", "markdown"], false);
  expect(color() === marker).toBe(false);
  await press(app, "shift+left", "mod+b");
  expect(saved(path)).toBe("- **가**");
  await configure(app, path, ["plugins", "markdown"]);
  await configure(app, path, ["keys", "markdown.bold"], "mod+shift+b");
  expect(color()).toBe(marker);
  await press(app, "mod+shift+b");
  expect(saved(path)).toBe("- **가******");
});

/** 목록을 `query`로 좁혀 맨 위의 것을 고른다. */
async function choose(app: App, list: string, query: string) {
  await app.type(`id:${list}-query`, query);
  await press(app, "enter");
}

test("설정 화면에서 Plugin을 끄고 켜면 파일에 저장된다", async () => {
  const { app, path } = await openWith("- **가**");
  const marker = app.spanStyle("text:**가").color;
  await press(app, "mod+,");
  await choose(app, "settings", "마크다운 서식 plugin");
  expect(app.texts()).toContain("[ ] 마크다운 서식");
  expect(JSON.parse(new Settings(settingsOf(path)).json())).toEqual({ plugins: { markdown: false } });
  expect(app.spanStyle("text:**가").color === marker).toBe(false);
  await press(app, "enter", "escape");
  expect(app.spanStyle("text:**가").color).toBe(marker);
  await app.type("id:page", "!"); // 닫으면 편집기로 돌아온다
  expect(saved(path)).toBe("- **가**!");
});

test("설정 화면에서 바꾼 키가 편집기의 기본 키보다 먼저 동작한다", async () => {
  const { app, path } = await openWith("- 가\n- 나");
  await press(app, "mod+,");
  await choose(app, "settings", "들여쓰기");
  await press(app, "enter", "mod+]");
  expect(JSON.parse(new Settings(settingsOf(path)).json())).toEqual({ keys: { "block.indent": "mod+]" } });
  await press(app, "escape", "mod+]");
  expect(saved(path)).toBe("- 가\n  - 나");
  await press(app, "shift+tab", "tab"); // 옮긴 뒤 옛 키는 아무것도 하지 않는다
  expect(saved(path)).toBe("- 가\n- 나");
});

test("설정 값 하나가 잘못되면 그 값만 기본값으로 쓰고 이유를 보여 준다", async () => {
  const { app, path } = await openWith("- 가\n- 나");
  await configure(app, path, ["keys", "block.indent"], "없는키+x");
  await configure(app, path, ["keys", "block.outdent"], "mod+[");
  expect(app.shows("text:/keys.block.indent/")).toBe(true);
  await press(app, "tab");
  expect(saved(path)).toBe("- 가\n  - 나");
  await press(app, "mod+[");
  expect(saved(path)).toBe("- 가\n- 나");
});

test("상태 표시줄에 Vault, Page, 커서 자리, 고른 Block 수가 보인다", async () => {
  const { app, path } = await openWith("- 가\n- 나");
  const status = () => app.texts().slice(app.texts().lastIndexOf(path.replace(/^.*\/|\.db$/g, "")) + 1);
  expect(status().slice(1, 3)).toEqual(["2:4", ""]);
  await press(app, "shift+up");
  expect(status()[2]).toBe("Block 2개");
});

test("Theme 항목을 바꾸면 바로 보이고, 새 Theme으로 저장해 바꿔 끼운다", async () => {
  const { app, path } = await openWith("- 가");
  const size = () => app.spanStyle("text:가").fontSize;
  expect(app.spanStyle("text:가").fontFamily).toBe("Menlo");
  await press(app, "mod+,");
  await choose(app, "settings", "새 Theme");
  await app.type("id:prompt", "큰 글자");
  await press(app, "enter");
  await app.clear("id:settings-query");
  await choose(app, "settings", "글자 크기");
  await press(app, "mod+a");
  await app.type("id:prompt", "100");
  await press(app, "enter");
  expect(app.shows("text:/8부터 40까지/")).toBe(true);
  expect(size()).toBe(14);
  await press(app, "mod+a");
  await app.type("id:prompt", "20");
  await press(app, "enter");
  expect(size()).toBe(20);
  await app.clear("id:settings-query");
  await choose(app, "settings", "TUI");
  expect(size()).toBe(14);
  await configure(app, path, ["theme"], "큰 글자");
  expect(size()).toBe(20);
});

/** 사이드바에 보이는 줄. */
const side = (app: App) => app.texts().slice(0, app.count("id:sidebar-row"));
/** 미니버퍼에 `text`를 써서 답한다. */
async function answer(app: App, text: string) {
  await press(app, "mod+a");
  await app.type("id:prompt", text);
  await press(app, "enter");
}

test("Page를 만들고 사이드바에서 오가며 이름을 바꾼다", async () => {
  const { app, path } = await openWith("- 가");
  await press(app, "mod+n");
  await answer(app, "Rust 메모");
  expect(side(app)).toEqual(["시작", "Rust 메모"]);
  await app.type("id:page", "나");
  await press(app, "mod+0", "up", "enter");
  expect(lines(app)).toEqual(["- 가"]);
  await press(app, "mod+n");
  await answer(app, " rust 메모 "); // 있는 이름이면 그 Page를 연다
  expect(side(app)).toEqual(["시작", "Rust 메모"]);
  expect(lines(app)).toEqual(["- 나"]);
  await press(app, "f2");
  await answer(app, "시작");
  expect(app.shows("text:/이미 있다/")).toBe(true);
  await answer(app, "RUST");
  expect(side(app)).toEqual(["시작", "RUST"]);
  await app.type("id:page", "다"); // 이름을 바꿔도 쓰던 자리로 돌아온다
  const vault = new Vault(path);
  expect(vault.openPage(vault.rows()[1].id).text).toBe("- 다나");
});

/** 새로 만들고 이름을 답한다. */
async function make(app: App, kind: "page" | "folder" | "section", name: string) {
  await press(app, { page: "mod+n", folder: "mod+shift+n", section: "mod+alt+n" }[kind]);
  await answer(app, name);
}

test("Folder를 중첩하고 Page 하나를 여러 Folder에 넣는다", async () => {
  const { app } = await openWith("- 가");
  await press(app, "mod+0");
  await make(app, "folder", "일");
  await make(app, "folder", "회의");
  await make(app, "page", "12월");
  expect(side(app)).toEqual(["시작", "▾ 일", "  ▾ 회의", "    12월"]);
  await press(app, "mod+shift+m", "enter"); // 지금 Page를 «일»에도 넣는다
  expect(app.shows("text:[x] 일")).toBe(true);
  expect(app.shows("text:[x] 일 / 회의")).toBe(true);
  await press(app, "escape");
  expect(side(app)).toEqual(["시작", "▾ 일", "  ▾ 회의", "    12월", "  12월"]);
  await press(app, "mod+0", "up", "left"); // «회의»에서 접는다
  await press(app, "mod+0");
  expect(side(app)).toEqual(["시작", "▾ 일", "  ▸ 회의", "  12월"]);
});

test("Folder를 지워도 Page는 남아 루트에 보인다", async () => {
  const { app } = await openWith("- 가");
  await make(app, "folder", "일");
  await make(app, "page", "메모");
  expect(side(app)).toEqual(["시작", "▾ 일", "  메모"]);
  await press(app, "mod+0", "up", "mod+backspace");
  expect(side(app)).toEqual(["시작", "메모"]);
});

test("Folder마다 직접 정한 순서와 이름순을 고른다", async () => {
  const { app } = await openWith("- 가");
  await make(app, "page", "나");
  await make(app, "page", "가");
  await press(app, "mod+0", "alt+shift+up");
  expect(side(app)).toEqual(["시작", "가", "나"]);
  await press(app, "mod+alt+s");
  expect(side(app)).toEqual(["가", "나", "시작"]);
  await press(app, "alt+shift+down");
  expect(app.shows("text:/순서를 바꿀 수 없다/")).toBe(true);
  await press(app, "mod+alt+s", "alt+shift+up");
  expect(side(app)).toEqual(["가", "시작", "나"]);
});

test("Section으로 나눠 묶고, 새 항목은 커서가 있는 Section에 들어간다", async () => {
  const { app } = await openWith("- 가");
  await press(app, "mod+0");
  await make(app, "section", "진행");
  await make(app, "page", "나");
  await make(app, "folder", "일");
  expect(side(app)).toEqual(["시작", "── 진행", "나", "▾ 일"]);
  await press(app, "mod+0", "up", "up", "up"); // Section 밖
  await make(app, "page", "다");
  expect(side(app)).toEqual(["시작", "다", "── 진행", "나", "▾ 일"]);
  await press(app, "mod+0", "alt+shift+down");
  expect(side(app)).toEqual(["시작", "── 진행", "다", "나", "▾ 일"]);
  await press(app, "up", "mod+backspace");
  expect(side(app)).toEqual(["시작", "다", "나", "▾ 일"]);
});

test("같은 Page가 Folder마다 다른 Section에 있다", async () => {
  const { app } = await openWith("- 가");
  await make(app, "folder", "일");
  await make(app, "section", "보관");
  await make(app, "page", "메모");
  await press(app, "mod+0", "up", "up", "left"); // «일»을 접으면 새 Folder는 루트에 생긴다
  await make(app, "folder", "글");
  await press(app, "escape", "mod+shift+m");
  await choose(app, "folders", "글");
  await press(app, "escape", "mod+0", "up", "right");
  expect(side(app)).toEqual(["시작", "▾ 일", "  ── 보관", "  메모", "▾ 글", "  메모"]);
});

test("Page Link를 따라가고, 없는 Page는 처음 쓸 때 만든다", async () => {
  const { app, path } = await openWith("- [[없는 것]]");
  const link = app.spanStyle("text:없는");
  expect(link.underline).toBe(true);
  expect(app.spanStyle("text:[[").underline).toBe(true);
  await press(app, "mod+o");
  expect(lines(app)).toEqual(["- "]);
  expect(side(app)).toEqual(["시작"]);
  await app.type("id:page", "글");
  expect(side(app)).toEqual(["시작", "없는 것"]);
  await app.type("id:page", " [[ 시작 ]]");
  await press(app, "mod+o");
  expect(lines(app)).toEqual(["- [[없는 것]]"]);
  expect(new Vault(path).openNamed("없는 것").text).toBe("- 글 [[ 시작 ]]");
});

test("Page 이름을 바꾸면 지금 보는 Page의 링크도 바뀐다", async () => {
  const { app, path } = await openWith("- [[메모]]\n- [[시작]]");
  await make(app, "page", "메모");
  await press(app, "mod+0", "up", "enter", "mod+0", "down", "f2");
  await answer(app, "글");
  expect(lines(app)).toEqual(["- [[글]]", "- [[시작]]"]);
  await press(app, "f2");
  await answer(app, "처음");
  expect(lines(app)).toEqual(["- [[글]]", "- [[처음]]"]);
  expect(saved(path)).toBe("- [[글]]\n- [[처음]]");
});

test("지운 Page는 휴지통에서 되살릴 수 있고, 링크는 없는 Page로 가는 링크가 된다", async () => {
  const { app } = await openWith("- [[메모]]");
  await make(app, "page", "메모");
  await app.type("id:page", "옛글");
  await press(app, "mod+0", "mod+backspace");
  expect(side(app)).toEqual(["시작"]);
  expect(lines(app)).toEqual(["- [[메모]]"]);
  await press(app, "mod+0", "mod+o"); // 편집 화면에서 따라간다
  expect(lines(app)).toEqual(["- "]);
  await app.type("id:page", "새글");
  await press(app, "mod+alt+backspace");
  expect(app.shows("text:30일 뒤 영구 삭제")).toBe(true);
  await press(app, "enter", "escape");
  expect(side(app).sort()).toEqual(["메모", "메모 (2)", "시작"]);
});

test("휴지통의 Page는 30일이 지나면 영구 삭제된다", async () => {
  const { app } = await openWith("- 가");
  await make(app, "page", "메모");
  await press(app, "mod+0", "mod+backspace", "mod+alt+backspace");
  const day = 24 * 60 * 60 * 1000;
  await app.clock?.fastForward(29 * day);
  expect(app.shows("text:1일 뒤 영구 삭제")).toBe(true);
  await app.clock?.fastForward(day);
  expect(app.count("text:/영구 삭제/")).toBe(0);
});

test("이 Page를 가리키는 Block을 아래에 접어서 모아 보여 준다", async () => {
  const { app, path } = await openWith("- 하나\n- 둘\n  - [[메모]]를 본다");
  await press(app, "up", "mod+up"); // «둘»을 접는다
  await make(app, "page", "메모");
  expect(app.shows("text:▸ Backlink 1")).toBe(true);
  expect(app.shows("text:[[메모]]를 본다")).toBe(false);
  await press(app, "mod+shift+b");
  expect(app.shows("text:[[메모]]를 본다")).toBe(true);
  await press(app, "enter"); // 그 Block으로 간다
  await app.type("id:page", "!");
  expect(lines(app)).toEqual(["- 하나", "- 둘", "  - ![[메모]]를 본다"]);
  await configure(app, path, ["plugins", "backlink"], false);
  await press(app, "mod+0", "down", "enter");
  expect(app.count("id:backlinks")).toBe(0);
});

test("빠른 전환 창에서 Page를 찾아 열거나 새로 만들고, 명령을 부른다", async () => {
  const { app } = await openWith("- 가");
  await press(app, "mod+k");
  await choose(app, "switcher", "회의록");
  expect(side(app)).toEqual(["시작", "회의록"]);
  await app.type("id:page", "나");
  await press(app, "mod+k");
  await choose(app, "switcher", "시");
  expect(lines(app)).toEqual(["- 가"]);
  await press(app, "mod+k");
  await choose(app, "switcher", ">들여");
  expect(app.count("id:switcher")).toBe(0);
  await press(app, "mod+k", "escape");
  await app.type("id:page", "!");
  expect(lines(app)).toEqual(["- !가"]);
});

test("빠른 전환 창에서 Vault를 만들고 오간다", async () => {
  const { app, path } = await openWith("- 가");
  const name = path.replace(/^.*\/|\.db$/g, "");
  await press(app, "mod+k");
  await app.type("id:switcher-query", `${name}-회사`);
  await press(app, "down", "enter"); // «새 Page» 다음이 «새 Vault»다
  expect(app.storage().lastVault).toBe(path.replace(".db", "-회사.db"));
  expect(lines(app)).toEqual(["- "]);
  await app.type("id:page", "일");
  await press(app, "mod+k");
  await choose(app, "switcher", `${name} vault`);
  expect(app.storage().lastVault).toBe(path);
  expect(lines(app)).toEqual(["- 가"]);
  expect(saved(path.replace(".db", "-회사.db"))).toBe("- 일");
});

test("Vault 전체에서 글자를 찾아 그 Block으로 간다", async () => {
  const { app, path } = await openWith("- 하나\n- 새 메모장을 샀다");
  await make(app, "page", "딴 곳");
  await press(app, "mod+shift+f");
  await choose(app, "switcher", "메모");
  await app.type("id:page", "!");
  expect(lines(app)).toEqual(["- 하나", "- !새 메모장을 샀다"]);
  await press(app, "mod+k");
  await app.type("id:switcher-query", "/!새");
  expect(app.shows("text:!새 메모장을 샀다")).toBe(true);
  await press(app, "escape");
  await configure(app, path, ["plugins", "search"], false);
  await press(app, "mod+shift+f");
  expect(app.count("id:switcher")).toBe(0);
});

test("체크박스를 붙이고 완료 상태를 바꾼다", async () => {
  const { app, path } = await openWith("- 하나\n- 둘");
  await press(app, "mod+enter");
  expect(lines(app)).toEqual(["- 하나", "- [ ] 둘"]);
  await press(app, "mod+enter");
  expect(lines(app)).toEqual(["- 하나", "- [x] 둘"]);
  expect(app.spanStyle("text:둘").lineThrough).toBe(true);
  await press(app, "mod+z");
  expect(saved(path)).toBe("- 하나\n- [ ] 둘");
  await configure(app, path, ["plugins", "task"], false);
  await press(app, "mod+enter");
  expect(lines(app)).toEqual(["- 하나", "- [ ] 둘"]);
});

test("코드 블록을 언어에 맞게 칠하고 Marker를 남긴다", async () => {
  const { app, path } = await openWith("- ```ts\n  const a = 1;\n  ```");
  expect(lines(app)).toEqual(["- ```ts", "  const a = 1;", "  ```"]);
  const plain = app.spanStyle("text:a =").color;
  expect(app.spanStyle("text:const").color === plain).toBe(false);
  await configure(app, path, ["plugins", "code_block"], false);
  expect(app.spanStyle("text:const").color).toEqual(app.spanStyle("text:a =").color);
});

test("일반 링크를 키로 연다", async () => {
  const { app } = await openWith("- [글](example.com/a)\n- https://example.com/b");
  await press(app, "mod+o", "up", "mod+o");
  expect(app.openedUrls()).toEqual(["https://example.com/b", "https://example.com/a"]);
  expect(lines(app)[0]).toBe("- [글](example.com/a)");
});

/** `Alt`를 누른 채 그 줄을 마우스로 누른다. */
async function altClick(app: App, line: string) {
  await app.keyboard.down("alt");
  await app.press(`text:${line}`);
  await app.keyboard.up("alt");
}

test("Cmd+D로 다른 Block의 같은 단어까지 고르고 함께 고친다", async () => {
  const { app, path } = await openWith("- apple\n- pear\n- apple");
  await press(app, "mod+d", "mod+d");
  await app.type("id:page", "fig");
  expect(saved(path)).toBe("- fig\n- pear\n- fig");
  await press(app, "enter");
  expect(saved(path)).toBe("- fig\n- \n- pear\n- fig\n- ");
  await press(app, "mod+z", "mod+z");
  expect(lines(app)[1]).toBe("- pear");
});

test("Alt+클릭으로 여러 Block에 커서를 두고, 경계를 넘으면 모두 Block Selection이 된다", async () => {
  const { app, path } = await openWith("- 가\n- 나\n- 다\n- 라\n- 마");
  await press(app, "up", "up", "up", "up");
  await altClick(app, "- 라");
  await app.type("id:page", "!");
  expect(lines(app).filter((line) => line.includes("!")).length).toBe(2);
  await press(app, "shift+down");
  await press(app, "tab");
  expect(lines(app).map((line) => line.replace("!", ""))).toEqual(["- 가", "- 나", "- 다", "  - 라", "  - 마"]); // 맨 앞의 묶음은 들어갈 곳이 없다
  await press(app, "backspace");
  expect(saved(path).split("\n").length).toBe(1);
});

test("멀티 커서를 끄면 커서가 늘어나지 않는다", async () => {
  const { app, path } = await openWith("- 하나\n- 가\n- 가");
  await configure(app, path, ["plugins", "multi_cursor"], false);
  await press(app, "mod+d", "mod+d");
  await altClick(app, "- 하나");
  await app.type("id:page", "!");
  expect(lines(app).filter((line) => line.includes("!")).length).toBe(1);
});

test("Page를 문단처럼 이어서 읽는다", async () => {
  const { app, path } = await openWith("- # 제목\n  - **하나**\n    이어서\n- 둘");
  const ids = () => new Vault(path).search("이어서").map(({ block }) => block);
  const before = ids();
  await press(app, "mod+shift+d");
  expect(app.count("id:page")).toBe(0);
  expect(lines(app)).toEqual(["# 제목", "**하나**", "이어서", "둘"]); // 빈 줄은 글이 없어 나오지 않는다
  expect(app.spanStyle("text:제목").fontSize > app.spanStyle("text:이어서").fontSize).toBe(true);
  expect(app.spanStyle("text:하나").fontWeight).toBe(700);
  await press(app, "enter", "tab", "backspace");
  expect(saved(path)).toBe("- # 제목\n  - **하나**\n    이어서\n- 둘");
  await make(app, "page", "딴 곳"); // 다른 Page는 그대로 편집한다
  expect(app.count("id:page")).toBe(1);
  await press(app, "mod+0", "up", "enter");
  expect(app.count("id:document")).toBe(1);
  await press(app, "mod+shift+d");
  expect(lines(app)[0]).toBe("- # 제목");
  expect(ids()).toEqual(before);
});

test("폴더로 내보낸 것을 다른 Vault로 가져온다", async () => {
  const { app, path } = await openWith("- 하나\n  - [[메모]]");
  await make(app, "folder", "일");
  await make(app, "page", "메모");
  await app.type("id:page", "글");
  const folder = path.replace(/^.*\/(.*)\.db$/, "/tmp/outline-memo-tests/$1");
  await press(app, "mod+k");
  await choose(app, "switcher", ">내보내기");
  await answer(app, folder);
  expect(app.shows("text:Page 2개를 내보냄")).toBe(true);

  const other = await openWith("- 원래 글");
  await press(other.app, "mod+k");
  await choose(other.app, "switcher", ">가져오기");
  await answer(other.app, folder);
  expect(side(other.app)).toEqual(["시작", "▾ 일", "  메모", "시작 (2)"]);
  expect(lines(other.app)).toEqual(["- 원래 글"]);
  await press(other.app, "mod+k");
  await choose(other.app, "switcher", "시작 (2)");
  expect(lines(other.app)).toEqual(["- 하나", "  - [[메모]]"]);
});

test("저널을 켜면 날마다 그날의 Journal Page가 생긴다", async () => {
  const { app, path } = await openWith("- 가");
  await app.clock?.setSystemTime(new Date(2026, 11, 23, 23, 59, 0).getTime());
  await app.clock?.runFor(2000);
  expect(side(app)).toEqual(["시작"]); // 처음에는 꺼져 있다
  await configure(app, path, ["plugins", "journal"], true);
  await app.clock?.runFor(1000);
  expect(side(app)).toEqual(["시작", "▾ 저널", "  2026-12-23"]);
  await app.clock?.runFor(60_000);
  expect(side(app)).toEqual(["시작", "▾ 저널", "  2026-12-23", "  2026-12-24"]);
  expect(lines(app)).toEqual(["- 가"]); // 쓰던 Page를 바꾸지 않는다
  await press(app, "mod+j");
  await app.type("id:page", "오늘");
  expect(new Vault(path).openNamed("2026-12-24").text).toBe("- 오늘");
});

test("Block 참조를 켜면 다른 Page의 Block을 끼워 보여 주고, 잘라 붙여도 끊기지 않는다", async () => {
  const { app, path } = await openWith("- 원본\n- 끝");
  await press(app, "up", "mod+shift+c");
  expect(app.clipboard()).toBe(null); // 처음에는 꺼져 있다
  await configure(app, path, ["plugins", "block_ref"], true);
  await press(app, "mod+shift+c");
  const id = new Vault(path).search("원본")[0].block;
  expect(app.clipboard()).toBe(`((${id}))`);
  await make(app, "page", "메모");
  await press(app, "mod+v");
  expect(saved(path)).toBe("- 원본\n- 끝");
  expect(app.shows("text:원본")).toBe(true);

  await press(app, "mod+o"); // 가리킨 Block으로 간다
  expect(lines(app)).toEqual(["- 원본", "- 끝"]);
  await app.type("id:page", "새 ");
  await press(app, "shift+down", "shift+up", "mod+x"); // Block째 잘라
  expect(saved(path)).toBe("- 끝");
  await make(app, "page", "딴 곳");
  await press(app, "mod+v"); // 다른 Page에 붙인다
  await press(app, "mod+k");
  await choose(app, "switcher", "메모");
  expect(app.shows("text:새 원본")).toBe(true);
  await configure(app, path, ["plugins", "block_ref"], false);
  expect(app.count("text:새 원본")).toBe(0);
});

test("없는 Page를 띄워 둔 사이에 같은 이름의 Page가 생겨도 덮어쓰지 않는다", async () => {
  const { app, path } = await openWith("- [[메모]]");
  await make(app, "page", "메모");
  await app.type("id:page", "옛글");
  await press(app, "mod+0", "mod+backspace", "mod+0", "mod+o", "mod+alt+backspace", "enter", "escape");
  await app.type("id:page", "새글");
  expect(new Vault(path).openNamed("메모").text).toBe("- 옛글");
  expect(new Vault(path).openNamed("메모 (2)").text).toBe("- 새글");
});

test("Document View를 끄고 켜도 그사이에 쓴 글이 남는다", async () => {
  const { app, path } = await openWith("- 나");
  await press(app, "mod+shift+d");
  await configure(app, path, ["plugins", "document_view"], false);
  await app.type("id:page", "가");
  await configure(app, path, ["plugins", "document_view"], true);
  await configure(app, path, ["plugins", "document_view"], false);
  await app.type("id:page", "다");
  expect([...saved(path)].sort().join("")).toBe([..."- 가나다"].sort().join(""));
});

test("앱을 다시 열면 마지막 Vault와 Page, 내용이 그대로 열린다", async () => {
  const path = newVault();
  const app = await openVault(path);
  await app.type("id:page", "남는 내용");
  const { lastVault, lastPage } = app.storage();
  expect(lastVault).toBe(path);
  const again = await openVault(lastVault, lastPage);
  expect(lines(again)).toEqual(["- 남는 내용"]);
  expect(again.storage().lastPage).toBe(lastPage);
});

test("Vault를 열 수 없으면 이유를 보여 준다", async () => {
  const app = await open("./App.tsx", { platform: "macos", storage: { lastVault: "App.tsx", settings: settingsOf(newVault()) } });
  await app.waitFor("text:/Vault를 열지 못했습니다/");
});
