import { mergeAttributes, Node, wrappingInputRule } from '@tiptap/core';
import {
  NodeViewContent,
  NodeViewWrapper,
  ReactNodeViewRenderer,
  type ReactNodeViewProps,
} from '@tiptap/react';

export type CalloutVariant = 'note' | 'tip' | 'warning' | 'danger';

const CALLOUT_LABELS: Record<CalloutVariant, { label: string; glyph: string }> = {
  note: { label: 'Note', glyph: 'i' },
  tip: { label: 'Tip', glyph: '✦' },
  warning: { label: 'Warning', glyph: '!' },
  danger: { label: 'Danger', glyph: '×' },
};

const VARIANTS: CalloutVariant[] = ['note', 'tip', 'warning', 'danger'];

function CalloutNodeView({ node, updateAttributes, editor }: ReactNodeViewProps) {
  const rawVariant = String(node.attrs.variant ?? 'note');
  const variant: CalloutVariant = VARIANTS.includes(rawVariant as CalloutVariant)
    ? (rawVariant as CalloutVariant)
    : 'note';
  const meta = CALLOUT_LABELS[variant];
  const editable = editor.isEditable;

  return (
    <NodeViewWrapper
      className={`nc-callout nc-callout--${variant}`}
      data-type="callout"
      data-variant={variant}
    >
      <div className="nc-callout-header" contentEditable={false}>
        <span className="nc-callout-badge">
          <span className="nc-callout-glyph" aria-hidden="true">
            {meta.glyph}
          </span>
          <span>{meta.label}</span>
        </span>
        {editable && (
          <div className="nc-callout-variants" role="group" aria-label="Callout type">
            {VARIANTS.map((v) => (
              <button
                key={v}
                type="button"
                className={`nc-block-chip ${v === variant ? 'nc-block-chip--active' : ''}`}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => updateAttributes({ variant: v })}
              >
                {CALLOUT_LABELS[v].label}
              </button>
            ))}
          </div>
        )}
      </div>
      <NodeViewContent className="nc-callout-content" />
    </NodeViewWrapper>
  );
}

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    callout: {
      setCallout: (variant?: CalloutVariant) => ReturnType;
      toggleCallout: (variant?: CalloutVariant) => ReturnType;
    };
  }
}

export const CalloutExtension = Node.create({
  name: 'callout',
  group: 'block',
  content: 'block+',
  defining: true,

  addAttributes() {
    return {
      variant: {
        default: 'note',
        parseHTML: (el) => (el as HTMLElement).getAttribute('data-variant') || 'note',
        renderHTML: (attrs) => ({ 'data-variant': String(attrs.variant ?? 'note') }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="callout"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'callout' }), 0];
  },

  addCommands() {
    return {
      setCallout:
        (variant: CalloutVariant = 'note') =>
        ({ commands }) =>
          commands.wrapIn(this.name, { variant }),
      toggleCallout:
        (variant: CalloutVariant = 'note') =>
        ({ commands }) =>
          commands.toggleWrap(this.name, { variant }),
    };
  },

  addInputRules() {
    return [
      wrappingInputRule({
        find: /^:::(note|tip|warning|danger)\s$/,
        type: this.type,
        getAttributes: (m) => ({
          variant: (m[1]?.toLowerCase() as CalloutVariant) ?? 'note',
        }),
        joinPredicate: () => false,
      }),
      wrappingInputRule({
        find: /^>\s?\[!(NOTE|TIP|WARNING|DANGER|IMPORTANT)\]\s$/i,
        type: this.type,
        getAttributes: (m) => {
          const raw = m[1]?.toLowerCase() ?? 'note';
          const mapped: CalloutVariant = raw === 'important' ? 'danger' : (raw as CalloutVariant);
          return { variant: VARIANTS.includes(mapped) ? mapped : 'note' };
        },
        joinPredicate: () => false,
      }),
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(CalloutNodeView);
  },
});
