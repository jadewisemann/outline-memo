import { Clipboard } from "nsh";
import { notice } from "../ui";
import { openBlock } from "../workspace";
import type { Plugin } from ".";

export const blockRef: Plugin = {
  id: "block_ref",
  title: "Block 참조",
  on: false,
  syntax: "blockRef",
  inserts: (vault, shown) =>
    vault.blockRefs(shown).map(({ line, block, text }) => ({ id: block, line, text: text ?? "없는 Block" })),
  commands: [
    {
      id: "block_ref.copy",
      title: "이 Block의 참조 복사",
      key: "mod+shift+c",
      run({ vault, selections }) {
        void Clipboard.writeText(`((${vault.blockId(selections()[selections().length - 1].head)}))`);
        notice.set("Block 참조를 복사함");
      },
    },
    {
      id: "block_ref.follow",
      title: "참조한 Block으로 가기",
      key: "mod+o",
      run({ vault, selections }) {
        const found = vault.blockRefAt(selections()[selections().length - 1].head);
        if (!found) return false;
        openBlock(found.page, found.block);
      },
    },
  ],
};
