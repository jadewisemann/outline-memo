import type { Plugin } from ".";

export const multiCursor: Plugin = {
  id: "multi_cursor",
  title: "멀티 커서",
  on: true,
  manyCarets: true,
  commands: [
    {
      id: "multi_cursor.next",
      title: "같은 단어를 하나 더 선택",
      key: "mod+d",
      run: ({ editor }) => editor.run("selectNextOccurrence"),
    },
  ],
};
