import { computed, setTheme } from "nsh";
import type { EditorDecoration } from "nsh/base";
import type { Span, SpanKind } from "outline-core";

export interface Theme {
  /** 이름이 곧 `text-*`와 `bg-*` 클래스의 이름인 색. */
  colors: Record<string, string>;
  fontSize: number;
  lineHeight: number;
  /** 헤딩 단계마다 글자가 커지는 배율. */
  headingScale: number[];
  /** Marker가 보이는 정도(0부터 1). */
  markerOpacity: number;
}

const TUI: Theme = {
  colors: {
    background: "#14161b",
    foreground: "#d5d8df",
    muted: "#1d2027",
    "muted-foreground": "#8a90a0",
    primary: "#8ab4f8",
    "primary-foreground": "#14161b",
    border: "#2c303a",
    ring: "#8ab4f8",
    strong: "#f3f4f7",
    code: "#e5b567",
    "heading-1": "#8ab4f8",
    "heading-2": "#e5b567",
    "heading-3": "#98c379",
    "heading-4": "#c792ea",
    "heading-5": "#56b6c2",
    "heading-6": "#e08a92",
  },
  fontSize: 14,
  lineHeight: 22,
  headingScale: [1.6, 1.4, 1.25, 1.15, 1.05, 1],
  markerOpacity: 0.45,
};

export const theme = computed((): Theme => TUI);

/** 앱 전체의 색과 모서리를 지금 Theme에 맞춘다. */
export function applyTheme() {
  const { colors: base, markerOpacity } = theme();
  const marker = `color-mix(in srgb, ${base.foreground} ${markerOpacity * 100}%, transparent)`;
  const colors = { ...base, marker };
  setTheme({ cssVars: { theme: { radius: "0" }, light: colors, dark: colors } });
}

/** 서식마다 글자의 굵기와 모양. */
const SHAPE: Partial<Record<SpanKind, string>> = {
  heading: "font-bold",
  bold: "font-bold",
  italic: "italic",
  strike: "line-through",
};

/** 서식마다의 색 이름. 색이 겹치면 안쪽 서식의 색을 쓴다. */
const COLOR: Partial<Record<SpanKind, string>> = {
  marker: "marker",
  bold: "strong",
  strike: "muted-foreground",
  code: "code",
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
