import { type App, expect, open, test } from "nsh/test";
import { Vault } from "outline-core";

let count = 0;
/** 이 테스트만 쓰는 Vault 파일. */
const newVault = () => `.nsh/test-vaults/${Date.now()}-${count++}.db`;

async function openVault(lastVault: string, lastPage?: string) {
  const app = await open("./App.tsx", { storage: lastPage ? { lastVault, lastPage } : { lastVault } });
  await app.waitFor("id:page");
  await app.keyboard.press("mod+down");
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
const saved = (path: string) => new Vault(path).openPage().text;
const lines = (app: App) => app.texts();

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

// macOS에서 한글을 조합하는 중에 누른 Enter는 키 등록을 거치지 않고 글자로 들어온다.
test("입력기를 거쳐 들어온 줄바꿈도 새 Block이 된다", async () => {
  const { app, path } = await openWith("- 하나\n  - ");
  await app.type("id:page", "한글\n");
  await app.type("id:page", "다음");
  expect(lines(app)).toEqual(["- 하나", "  - 한글", "  - 다음"]);
  expect(saved(path)).toBe("- 하나\n  - 한글\n  - 다음");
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
  const app = await open("./App.tsx", { storage: { lastVault: "App.tsx" } });
  await app.waitFor("text:/Vault를 열지 못했습니다/");
});
