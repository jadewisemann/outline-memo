import type { Syntax } from "outline-core";
import type { JSX } from "nsh";
import type { Command, PageCommand } from "../commands";
import { pluginOn } from "../settings";
import { backlink } from "./backlink";
import { markdown } from "./markdown";
import { pageLink } from "./pageLink";

/**
 * 켜고 끌 수 있는 기능 하나(ADR 0003). 여기 적은 것이 Plugin이 앱에 더하는 전부이고,
 * 끄면 모두 거둬진다. 저장해 둔 Plugin 데이터는 끄더라도 남는다.
 */
export interface Plugin {
  id: string;
  title: string;
  /** 기본으로 켜는지. */
  on: boolean;
  /** 편집기에서 찾아 꾸밀 문법. */
  syntax?: Syntax;
  /** 편집기에 포커스가 있을 때 쓰는 명령. */
  commands?: PageCommand[];
  /** 어디에 포커스가 있든 쓰는 명령. */
  appCommands?: Command[];
  /** 편집기 아래에 보이는 화면. */
  panel?: () => JSX.Element;
}

export const plugins: Plugin[] = [markdown, pageLink, backlink];

export const active = () => plugins.filter(pluginOn);
