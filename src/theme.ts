import { computed, setTheme } from "nsh";
import type { EditorDecoration } from "nsh/base";
import type { Span, SpanKind } from "outline-core";
import { change, setting } from "./settings";

export interface Theme {
  /** 이름이 곧 `text-*`와 `bg-*` 클래스의 이름인 색. */
  colors: Record<string, string>;
  fontFamily: string;
  fontSize: number;
  lineHeight: number;
  /** 헤딩 단계마다 글자가 커지는 배율. */
  headingScale: number[];
  /** Marker가 보이는 정도(0부터 1). */
  markerOpacity: number;
  border: boolean;
  statusBar: boolean;
}

/** 기본 Theme. 다른 Theme은 여기서 바꾼 것만 적는다. */
const TUI: Theme = {
  colors: {
    background: "#14161b",
    foreground: "#d5d8df",
    "muted-foreground": "#8a90a0",
    primary: "#8ab4f8",
    border: "#3a3f4b",
    destructive: "#e08a92",
    strong: "#f3f4f7",
    code: "#e5b567",
    "heading-1": "#8ab4f8",
    "heading-2": "#e5b567",
    "heading-3": "#98c379",
    "heading-4": "#c792ea",
    "heading-5": "#56b6c2",
    "heading-6": "#e08a92",
    "code-string": "#98c379",
    "code-constant": "#d19a66",
    "code-keyword": "#c792ea",
    "code-function": "#8ab4f8",
    "code-type": "#e5b567",
  },
  fontFamily: "Menlo",
  fontSize: 14,
  lineHeight: 1.6,
  headingScale: [1.6, 1.4, 1.25, 1.15, 1.05, 1],
  markerOpacity: 0.45,
  border: true,
  statusBar: true,
};
export const DEFAULT_THEME = "TUI";

type Check = (value: unknown) => boolean;
const between = (low: number, high: number): Check => (v) => typeof v === "number" && v >= low && v <= high;
const isBoolean: Check = (v) => typeof v === "boolean";
const isColor: Check = (v) => typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v);

export interface ThemeField {
  /** 설정 파일에서 `themes.<이름>` 아래의 자리. */
  path: string[];
  title: string;
  valid: Check;
  /** 값이 어때야 하는지. */
  rule: string;
}

const field = (path: string, title: string, valid: Check, rule: string): ThemeField => ({
  path: path.split("."),
  title,
  valid,
  rule,
});
const COLOR_TITLES: Record<string, string> = {
  background: "바탕",
  foreground: "글자",
  "muted-foreground": "흐린 글자",
  primary: "강조",
  border: "테두리",
  destructive: "문제",
  strong: "굵은 글자",
  code: "코드",
  "code-string": "코드 문자열",
  "code-constant": "코드 상수",
  "code-keyword": "코드 예약어",
  "code-function": "코드 함수",
  "code-type": "코드 타입",
};

/** Theme에서 바꿀 수 있는 모든 것. */
export const themeFields: ThemeField[] = [
  field("font_family", "글꼴", (v) => typeof v === "string" && v !== "", "글꼴 이름이어야 한다"),
  field("font_size", "글자 크기", between(8, 40), "8부터 40까지의 수여야 한다"),
  field("line_height", "줄 높이 배율", between(1, 3), "1부터 3까지의 수여야 한다"),
  field(
    "heading_scale",
    "헤딩 배율",
    (v) => Array.isArray(v) && v.length === 6 && v.every(between(0.5, 4)),
    "0.5부터 4까지의 수 여섯 개여야 한다",
  ),
  field("marker_opacity", "Marker가 보이는 정도", between(0, 1), "0부터 1까지의 수여야 한다"),
  field("border", "테두리", isBoolean, "true나 false여야 한다"),
  field("status_bar", "상태 표시줄", isBoolean, "true나 false여야 한다"),
  ...Object.keys(TUI.colors).map((name) =>
    field(`colors.${name}`, `색: ${COLOR_TITLES[name] ?? `헤딩 ${name.at(-1)}`}`, isColor, "#rrggbb 모양이어야 한다"),
  ),
];

const camel = (name: string) => name.replace(/_(.)/g, (_, c: string) => c.toUpperCase());
/** `theme`에서 `path`의 값. */
export const valueAt = (theme: Theme, path: string[]): unknown =>
  path[0] === "colors" ? theme.colors[path[1]] : theme[camel(path[0]) as keyof Theme];

export const themeNames = () => [
  DEFAULT_THEME,
  ...Object.keys((setting(["themes"]) as object) ?? {}).filter((name) => name !== DEFAULT_THEME),
];
export const themeName = () => {
  const name = setting(["theme"]);
  return typeof name === "string" && themeNames().includes(name) ? name : DEFAULT_THEME;
};

/** 기본값에 설정 파일의 값을 덮은 지금 Theme. 잘못된 값은 덮지 않는다. */
export const theme = computed((): Theme => {
  const merged = { ...TUI, colors: { ...TUI.colors } };
  for (const { path, valid } of themeFields) {
    const value = setting(["themes", themeName(), ...path]);
    if (!valid(value)) continue;
    if (path[0] === "colors") merged.colors[path[1]] = value as string;
    else Object.assign(merged, { [camel(path[0])]: value });
  }
  return merged;
});

export const themeProblems = () => {
  const found: string[] = [];
  const name = setting(["theme"]);
  if (name !== undefined && name !== themeName()) found.push(`theme: 없는 Theme이다: ${String(name)}`);
  for (const theme of themeNames())
    for (const { path, valid, rule } of themeFields) {
      const value = setting(["themes", theme, ...path]);
      if (value !== undefined && !valid(value)) found.push(`themes.${theme}.${path.join(".")}: ${rule}`);
    }
  return found;
};

/** 지금 모습 그대로 `name`이라는 Theme을 만들고 그것으로 바꾼다. */
export function saveThemeAs(name: string) {
  const now = theme();
  for (const { path } of themeFields) change(["themes", name, ...path], valueAt(now, path));
  change(["theme"], name);
}

/** 앱 전체의 색과 글꼴, 모서리를 지금 Theme에 맞춘다. */
export function applyTheme() {
  const { colors: base, markerOpacity, fontFamily, border } = theme();
  const marker = `color-mix(in srgb, ${base.foreground} ${markerOpacity * 100}%, transparent)`;
  const colors = { ...base, marker, ...(!border && { border: "transparent" }) };
  setTheme({ cssVars: { theme: { radius: "0", "font-mono": fontFamily }, light: colors, dark: colors } });
}

/** 서식마다 글자의 굵기와 모양. */
const SHAPE: Partial<Record<SpanKind, string>> = {
  heading: "font-bold",
  bold: "font-bold",
  italic: "italic",
  strike: "line-through",
  pageLink: "underline",
  link: "underline",
  blockRef: "underline",
  done: "line-through",
  tokenComment: "italic",
};

/** 서식마다의 색 이름. 색이 겹치면 안쪽 서식의 색을 쓴다. */
const COLOR: Partial<Record<SpanKind, string>> = {
  marker: "marker",
  bold: "strong",
  strike: "muted-foreground",
  code: "code",
  pageLink: "primary",
  link: "primary",
  blockRef: "muted-foreground",
  checkbox: "primary",
  done: "muted-foreground",
  codeBlock: "foreground",
  tokenComment: "muted-foreground",
  tokenString: "code-string",
  tokenConstant: "code-constant",
  tokenKeyword: "code-keyword",
  tokenFunction: "code-function",
  tokenType: "code-type",
};

/** 서식을 화면의 모양으로 바꾼다. 글자는 그대로 두고 색과 굵기, 크기만 바꾼다. */
export function decorate({ kinds, level, range }: Span): EditorDecoration {
  const { fontSize, headingScale } = theme();
  const color = kinds.map((kind) => (kind === "heading" ? `heading-${level}` : COLOR[kind])).findLast(Boolean);
  return {
    range,
    class: [color && `text-${color}`, ...kinds.map((kind) => SHAPE[kind])].filter(Boolean).join(" "),
    fontSize: level > 0 ? fontSize * (headingScale[level - 1] ?? 1) : undefined,
  };
}
