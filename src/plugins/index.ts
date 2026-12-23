import type { Syntax } from "outline-core";
import type { PageCommand } from "../commands";
import { pluginOn } from "../settings";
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
}

export const plugins: Plugin[] = [markdown, pageLink];

export const active = () => plugins.filter(pluginOn);
