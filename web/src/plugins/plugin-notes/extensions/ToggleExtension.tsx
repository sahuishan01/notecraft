import { useState } from 'react';
import { mergeAttributes, Node } from '@tiptap/core';
import {
  NodeViewContent,
  NodeViewWrapper,
  ReactNodeViewRenderer,
  type ReactNodeViewProps,
} from '@tiptap/react';
import { replaceParagraphInputRule } from './inputRuleHelpers';

function ToggleBlockView({ node, updateAttributes, editor }: ReactNodeViewProps) {
  const persistedOpen = Boolean(node.attrs.open ?? true);
  const [readOnlyOpen, setReadOnlyOpen] = useState(persistedOpen);
  const editable = editor.isEditable;
  const isOpen = editable ? persistedOpen : readOnlyOpen;

  const handleToggle = () => {
    if (editable) {
      updateAttributes({ open: !persistedOpen });
    } else {
      setReadOnlyOpen((prev) => !prev);
    }
  };

  return (
    <NodeViewWrapper
      className={`nc-toggle ${isOpen ? 'nc-toggle--open' : ''}`}
      data-type="toggle-block"
      data-open={isOpen ? 'true' : 'false'}
    >
      <div className="nc-toggle-row">
        <button
          type="button"
          className="nc-toggle-chevron"
          contentEditable={false}
          aria-expanded={isOpen}
          aria-label={isOpen ? 'Collapse section' : 'Expand section'}
          onMouseDown={(e) => e.preventDefault()}
          onClick={handleToggle}
        >
          <span className="nc-toggle-arrow" aria-hidden="true">
            ▸
          </span>
        </button>
        <NodeViewContent className="nc-toggle-inner" />
      </div>
    </NodeViewWrapper>
  );
}

export const ToggleSummaryExtension = Node.create({
  name: 'toggleSummary',
  content: 'inline*',
  defining: true,
  isolating: true,

  parseHTML() {
    return [{ tag: 'div[data-type="toggle-summary"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'toggle-summary', class: 'nc-toggle-summary' }), 0];
  },

  addKeyboardShortcuts() {
    return {
      Enter: () => {
        const { state } = this.editor;
        const { $from } = state.selection;
        if ($from.parent.type.name !== this.name) return false;

        // Open the toggle and move focus into the first block of toggleContent
        const toggleDepth = $from.depth - 1;
        if (toggleDepth < 0) return false;
        const togglePos = $from.before(toggleDepth);
        const toggleNode = state.doc.nodeAt(togglePos);
        if (!toggleNode || toggleNode.type.name !== 'toggleBlock') return false;

        const summaryNode = toggleNode.child(0);
        const contentPos = togglePos + 1 + summaryNode.nodeSize + 2;

        return this.editor
          .chain()
          .command(({ tr }) => {
            if (!toggleNode.attrs.open) {
              tr.setNodeMarkup(togglePos, undefined, { ...toggleNode.attrs, open: true });
            }
            return true;
          })
          .setTextSelection(Math.min(contentPos, state.doc.content.size))
          .run();
      },
    };
  },
});

export const ToggleContentExtension = Node.create({
  name: 'toggleContent',
  content: 'block+',
  defining: true,
  isolating: true,

  parseHTML() {
    return [{ tag: 'div[data-type="toggle-content"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'toggle-content', class: 'nc-toggle-content' }), 0];
  },
});

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    toggleBlock: {
      insertToggleBlock: (summaryText?: string) => ReturnType;
    };
  }
}

export const ToggleBlockExtension = Node.create({
  name: 'toggleBlock',
  group: 'block',
  content: 'toggleSummary toggleContent',
  defining: true,
  isolating: true,

  addAttributes() {
    return {
      open: {
        default: true,
        parseHTML: (el) => (el as HTMLElement).getAttribute('data-open') !== 'false',
        renderHTML: (attrs) => ({ 'data-open': attrs.open === false ? 'false' : 'true' }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="toggle-block"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'toggle-block' }), 0];
  },

  addCommands() {
    return {
      insertToggleBlock:
        (summaryText = 'Toggle section') =>
        ({ commands }) =>
          commands.insertContent({
            type: this.name,
            attrs: { open: true },
            content: [
              {
                type: 'toggleSummary',
                content: summaryText ? [{ type: 'text', text: summaryText }] : [],
              },
              {
                type: 'toggleContent',
                content: [{ type: 'paragraph' }],
              },
            ],
          }),
    };
  },

  addInputRules() {
    return [
      replaceParagraphInputRule({
        find: /^>>>\s$/,
        createNode: () => {
          const summaryType = this.editor.schema.nodes.toggleSummary;
          const contentType = this.editor.schema.nodes.toggleContent;
          const paraType = this.editor.schema.nodes.paragraph;
          if (!summaryType || !contentType || !paraType) return null;
          return this.type.create({ open: true }, [
            summaryType.create(),
            contentType.create(null, [paraType.create()]),
          ]);
        },
      }),
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(ToggleBlockView);
  },
});
