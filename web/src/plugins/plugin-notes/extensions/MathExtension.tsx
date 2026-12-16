import { useEffect, useState } from 'react';
import { mergeAttributes, Node, nodeInputRule } from '@tiptap/core';
import { NodeViewWrapper, ReactNodeViewRenderer, type ReactNodeViewProps } from '@tiptap/react';
import katex from 'katex';
import { replaceParagraphInputRule } from './inputRuleHelpers';

function renderKatexHtml(latex: string, displayMode: boolean): string {
  const source = latex.trim() || (displayMode ? '\\text{Empty equation}' : 'x');
  return katex.renderToString(source, {
    displayMode,
    throwOnError: false,
    strict: 'ignore',
    output: 'html',
  });
}

function InlineMathView({ node, updateAttributes, deleteNode, editor }: ReactNodeViewProps) {
  const latex = String(node.attrs.latex ?? '');
  const [editing, setEditing] = useState(latex === '');
  const [draft, setDraft] = useState(latex);
  const editable = editor.isEditable;

  useEffect(() => {
    setDraft(latex);
  }, [latex]);

  const html = renderKatexHtml(editing ? draft : latex, false);

  const commit = () => {
    const trimmed = draft.trim();
    if (!trimmed) {
      deleteNode();
      return;
    }
    updateAttributes({ latex: trimmed });
    setEditing(false);
  };

  return (
    <NodeViewWrapper as="span" className="nc-inline-math-wrap" data-type="inline-math">
      <span
        className={`nc-inline-math ${editable ? 'nc-inline-math--editable' : ''}`}
        role={editable ? 'button' : undefined}
        tabIndex={editable ? 0 : undefined}
        title={editable ? 'Click to edit LaTeX formula' : latex}
        onClick={(e) => {
          if (!editable) return;
          e.stopPropagation();
          setDraft(latex);
          setEditing((prev) => !prev);
        }}
        onKeyDown={(e) => {
          if (!editable) return;
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            setEditing((prev) => !prev);
          }
        }}
        dangerouslySetInnerHTML={{ __html: html }}
      />
      {editable && editing && (
        <span
          className="nc-inline-math-popover"
          contentEditable={false}
          onClick={(e) => e.stopPropagation()}
        >
          <input
            type="text"
            className="nc-input"
            aria-label="Inline LaTeX expression"
            value={draft}
            placeholder="E = mc^2"
            autoFocus
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === 'Enter') {
                e.preventDefault();
                commit();
              } else if (e.key === 'Escape') {
                e.preventDefault();
                setDraft(latex);
                setEditing(false);
              }
            }}
          />
          <button
            type="button"
            className="nc-btn nc-btn-primary"
            onMouseDown={(e) => e.preventDefault()}
            onClick={commit}
          >
            Done
          </button>
          <button
            type="button"
            className="nc-btn"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => deleteNode()}
          >
            Remove
          </button>
        </span>
      )}
    </NodeViewWrapper>
  );
}

const MATH_PRESETS = [
  { label: 'Fraction', code: '\\frac{a + b}{c}' },
  { label: 'Integral', code: '\\int_{0}^{\\infty} e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}' },
  { label: 'Sum', code: '\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}' },
  { label: 'Matrix', code: '\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}' },
];

function MathBlockView({ node, updateAttributes, deleteNode, editor }: ReactNodeViewProps) {
  const latex = String(node.attrs.latex ?? '');
  const editable = editor.isEditable;
  const [editing, setEditing] = useState(editable && latex.trim() === '');
  const [draft, setDraft] = useState(latex);

  useEffect(() => {
    setDraft(latex);
  }, [latex]);

  const html = renderKatexHtml(editing ? draft : latex, true);

  const commit = () => {
    const trimmed = draft.trim();
    updateAttributes({ latex: trimmed || 'x^2 + y^2 = z^2' });
    setEditing(false);
  };

  return (
    <NodeViewWrapper className="nc-rich-card nc-math-block" data-type="math-block">
      <div className="nc-rich-card-head" contentEditable={false}>
        <span className="nc-mono-meta">LaTeX Math</span>
        {editable && (
          <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="nc-block-chip"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                if (editing) commit();
                else setEditing(true);
              }}
            >
              {editing ? 'Preview' : 'Edit'}
            </button>
            <button
              type="button"
              className="nc-block-chip"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => deleteNode()}
            >
              Remove
            </button>
          </div>
        )}
      </div>

      {editable && editing && (
        <div className="nc-math-editor" contentEditable={false} onClick={(e) => e.stopPropagation()}>
          <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
            {MATH_PRESETS.map((p) => (
              <button
                key={p.label}
                type="button"
                className="nc-block-chip"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => {
                  setDraft(p.code);
                  updateAttributes({ latex: p.code });
                }}
              >
                {p.label}
              </button>
            ))}
          </div>
          <textarea
            className="nc-input nc-mono-textarea"
            rows={3}
            aria-label="Block LaTeX expression"
            value={draft}
            placeholder="\\sum_{i=1}^{n} x_i"
            onChange={(e) => {
              setDraft(e.target.value);
              updateAttributes({ latex: e.target.value });
            }}
            onKeyDown={(e) => {
              e.stopPropagation();
              if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
                e.preventDefault();
                commit();
              }
            }}
          />
        </div>
      )}

      <div
        className="nc-math-render"
        aria-label={latex || 'Math formula'}
        onDoubleClick={() => {
          if (editable) setEditing(true);
        }}
        dangerouslySetInnerHTML={{ __html: html }}
      />
    </NodeViewWrapper>
  );
}

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    inlineMath: {
      insertInlineMath: (latex?: string) => ReturnType;
    };
    mathBlock: {
      insertMathBlock: (latex?: string) => ReturnType;
    };
  }
}

export const InlineMathExtension = Node.create({
  name: 'inlineMath',
  group: 'inline',
  inline: true,
  atom: true,

  addAttributes() {
    return {
      latex: {
        default: 'E = mc^2',
        parseHTML: (el) => (el as HTMLElement).getAttribute('data-latex') || '',
        renderHTML: (attrs) => ({ 'data-latex': String(attrs.latex ?? '') }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'span[data-type="inline-math"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['span', mergeAttributes(HTMLAttributes, { 'data-type': 'inline-math' }), String(HTMLAttributes['data-latex'] ?? '')];
  },

  addCommands() {
    return {
      insertInlineMath:
        (latex = 'E = mc^2') =>
        ({ commands }) =>
          commands.insertContent({ type: this.name, attrs: { latex } }),
    };
  },

  addInputRules() {
    return [
      nodeInputRule({
        find: /\$([^\s$](?:[^$\n]*?[^\s$])?)\$$/,
        type: this.type,
        getAttributes: (m) => ({ latex: m[1] ?? '' }),
      }),
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(InlineMathView);
  },
});

export const MathBlockExtension = Node.create({
  name: 'mathBlock',
  group: 'block',
  atom: true,

  addAttributes() {
    return {
      latex: {
        default: '\\int_{0}^{\\infty} e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}',
        parseHTML: (el) => (el as HTMLElement).getAttribute('data-latex') || '',
        renderHTML: (attrs) => ({ 'data-latex': String(attrs.latex ?? '') }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="math-block"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'math-block' }), String(HTMLAttributes['data-latex'] ?? '')];
  },

  addCommands() {
    return {
      insertMathBlock:
        (latex = '\\int_{0}^{\\infty} e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}') =>
        ({ commands }) =>
          commands.insertContent({ type: this.name, attrs: { latex } }),
    };
  },

  addInputRules() {
    return [
      replaceParagraphInputRule({
        find: /^\$\$\s$/,
        createNode: () => this.type.create({ latex: '' }),
      }),
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(MathBlockView);
  },
});
