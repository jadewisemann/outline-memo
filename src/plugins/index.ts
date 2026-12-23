import type { Lines, Syntax, Vault } from "outline-core";
import type { JSX } from "nsh";
import type { Command, PageCommand } from "../commands";
import { pluginOn } from "../settings";
import type { Choice } from "../ui";
import type { Workspace } from "../workspace";
import { backlink } from "./backlink";
import { blockRef } from "./blockRef";
import { codeBlock } from "./codeBlock";
import { documentView } from "./documentView";
import { journal } from "./journal";
import { link } from "./link";
import { markdown } from "./markdown";
import { multiCursor } from "./multiCursor";
import { pageLink } from "./pageLink";
import { search } from "./search";
import { task } from "./task";
import { transfer } from "./transfer";

/**
 * 켜고 끌 수 있는 기능 하나(ADR 0003). 여기 적은 것이 Plugin이 앱에 더하는 전부이고,
 * 끄면 모두 거둬진다. 저장해 둔 Plugin 데이터는 끄더라도 남는다.
 */
export interface Insert {
  /** 같은 줄 안에서 겹치지 않는 이름. */
  id: string;
  line: number;
  text: string;
}

export interface Plugin {
  id: string;
  title: string;
  /** 기본으로 켜는지. */
  on: boolean;
  /** 편집기에서 찾아 꾸밀 문법. */
  syntax?: Syntax;
  /** 편집기에 포커스가 있을 때 쓰는 명령. */
  commands?: PageCommand[];
  /** 편집기의 줄 아래에 끼워 보여 줄 글. `shown`은 화면에 보이는 줄이다. */
  inserts?: (vault: Vault, shown: Lines) => Insert[];
  /** 켜면 커서를 여러 개 둘 수 있다. */
  manyCarets?: boolean;
  /** 어디에 포커스가 있든 쓰는 명령. */
  appCommands?: Command[];
  /** 빠른 전환 창에서 `prefix`로 시작하는 글을 쓰면 대신 찾는다. */
  finder?: { prefix: string; title: string; find(query: string): Choice[] };
  /** 켜져 있는 동안 1초마다 부른다. */
  tick?: () => void;
  /** 편집기 대신 보여 줄 화면과, 지금 보여 줄지. */
  view?: { shown: () => boolean; render: (now: Workspace) => JSX.Element };
  /** 편집기 아래에 보이는 화면. */
  panel?: () => JSX.Element;
}

export const plugins: Plugin[] = [markdown, task, codeBlock, link, pageLink, backlink, search, multiCursor, documentView, transfer, journal, blockRef];

export const active = () => plugins.filter(pluginOn);
