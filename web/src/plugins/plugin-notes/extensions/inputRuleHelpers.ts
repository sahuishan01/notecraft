import { InputRule } from '@tiptap/core';
import type { NodeType } from '@tiptap/pm/model';

/**
 * Replaces an empty/prefix-only paragraph block with a block-level node
 * when typed at the start of a paragraph (e.g. `$$ `, ```` ```mermaid ````, `>>> `).
 */
export function replaceParagraphInputRule(config: {
  find: RegExp;
  createNode: (match: RegExpMatchArray) => ReturnType<NodeType['create']> | null;
}): InputRule {
  return new InputRule({
    find: config.find,
    handler: ({ state, range, match }) => {
      const $from = state.doc.resolve(range.from);
      if ($from.parent.type.name !== 'paragraph') return;
      const paraStart = $from.before($from.depth);
      const paraEnd = $from.after($from.depth);
      const node = config.createNode(match);
      if (!node) return;
      state.tr.replaceWith(paraStart, paraEnd, node);
    },
  });
}
