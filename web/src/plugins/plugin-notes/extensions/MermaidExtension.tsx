import { useEffect, useId, useState } from 'react';
import { mergeAttributes, Node } from '@tiptap/core';
import { NodeViewWrapper, ReactNodeViewRenderer, type ReactNodeViewProps } from '@tiptap/react';
import { replaceParagraphInputRule } from './inputRuleHelpers';

let renderSeq = 0;

const MERMAID_TEMPLATES: Array<{ label: string; code: string }> = [
  {
    label: 'Flowchart',
    code: 'flowchart TD\n  A[Idea] --> B{Validate}\n  B -->|Yes| C[Build]\n  B -->|No| D[Revise]',
  },
  {
    label: 'Sequence',
    code: 'sequenceDiagram\n  User->>Client: Open Note\n  Client->>Server: GET /items\n  Server-->>Client: 200 OK',
  },
  {
    label: 'Mindmap',
    code: 'mindmap\n  root((Project))\n    Planning\n      Scope\n      Milestones\n    Execution\n      Tests\n      Release',
  },
];

function useDocumentTheme(): 'dark' | 'light' {
  const [theme, setTheme] = useState<'dark' | 'light'>(() => {
    if (typeof document === 'undefined') return 'dark';
    return document.documentElement.getAttribute('data-theme') === 'light' ? 'light' : 'dark';
  });

  useEffect(() => {
    if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return;
    const obs = new MutationObserver(() => {
      setTheme(document.documentElement.getAttribute('data-theme') === 'light' ? 'light' : 'dark');
    });
    obs.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    return () => obs.disconnect();
  }, []);

  return theme;
}

function MermaidBlockView({ node, updateAttributes, deleteNode, editor }: ReactNodeViewProps) {
  const code = String(node.attrs.code ?? '');
  const editable = editor.isEditable;
  const theme = useDocumentTheme();
  const baseId = useId().replace(/[^a-zA-Z0-9_-]/g, '');

  const [mode, setMode] = useState<'preview' | 'code' | 'split'>('preview');
  const [showSourceRo, setShowSourceRo] = useState(false);
  const [svgHtml, setSvgHtml] = useState<string>('');
  const [renderError, setRenderError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const source = code.trim();
    if (!source) {
      setSvgHtml('');
      setRenderError(null);
      return;
    }

    const timer = window.setTimeout(async () => {
      try {
        const mod = await import('mermaid');
        const mermaid = mod.default;
        const isDark = theme === 'dark';
        mermaid.initialize({
          startOnLoad: false,
          suppressErrorRendering: true,
          securityLevel: 'strict',
          theme: isDark ? 'dark' : 'default',
          themeVariables: isDark
            ? {
                primaryColor: '#2d3330',
                primaryTextColor: '#e8e6df',
                primaryBorderColor: '#84ac97',
                lineColor: '#84ac97',
                secondaryColor: '#242926',
                tertiaryColor: '#1d211f',
              }
            : {
                primaryColor: '#ece8df',
                primaryTextColor: '#2a2d28',
                primaryBorderColor: '#4f7462',
                lineColor: '#4f7462',
                secondaryColor: '#f4f1ea',
                tertiaryColor: '#e2ddd2',
              },
        });

        const uniqueId = `nc-mmd-${baseId}-${++renderSeq}`;
        const result = await mermaid.render(uniqueId, source);
        if (!cancelled) {
          setSvgHtml(result.svg);
          setRenderError(null);
        }
      } catch (err) {
        if (!cancelled) {
          setRenderError(err instanceof Error ? err.message : 'Invalid Mermaid syntax');
        }
      }
    }, 160);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [code, theme, baseId]);

  const copyCode = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // clipboard unavailable
    }
  };

  return (
    <NodeViewWrapper
      className="nc-rich-card nc-mermaid-block"
      data-type="mermaid-block"
      contentEditable={false}
    >
      <div className="nc-rich-card-head">
        <span className="nc-mono-meta">Mermaid Diagram</span>
        <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap', alignItems: 'center' }}>
          {editable ? (
            <>
              {(['preview', 'split', 'code'] as const).map((m) => (
                <button
                  key={m}
                  type="button"
                  className={`nc-block-chip ${mode === m ? 'nc-block-chip--active' : ''}`}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => setMode(m)}
                >
                  {m[0]?.toUpperCase()}
                  {m.slice(1)}
                </button>
              ))}
              <select
                className="nc-block-chip"
                aria-label="Insert Mermaid template"
                value=""
                onChange={(e) => {
                  const found = MERMAID_TEMPLATES.find((t) => t.label === e.target.value);
                  if (found) {
                    updateAttributes({ code: found.code });
                  }
                }}
              >
                <option value="" disabled>
                  Templates
                </option>
                {MERMAID_TEMPLATES.map((t) => (
                  <option key={t.label} value={t.label}>
                    {t.label}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="nc-block-chip"
                onMouseDown={(e) => e.preventDefault()}
                onClick={copyCode}
              >
                {copied ? 'Copied' : 'Copy'}
              </button>
              <button
                type="button"
                className="nc-block-chip"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => deleteNode()}
              >
                Remove
              </button>
            </>
          ) : (
            <button
              type="button"
              className="nc-block-chip"
              onClick={() => setShowSourceRo((s) => !s)}
            >
              {showSourceRo ? 'Diagram' : 'Source'}
            </button>
          )}
        </div>
      </div>

      <div className={`nc-mermaid-body ${editable && mode === 'split' ? 'nc-mermaid-body--split' : ''}`}>
        {((editable && (mode === 'code' || mode === 'split')) || (!editable && showSourceRo)) && (
          <textarea
            className="nc-input nc-mono-textarea"
            rows={7}
            readOnly={!editable}
            aria-label="Mermaid diagram definition"
            value={code}
            placeholder="flowchart TD&#10;  A[Start] --> B[End]"
            onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => e.stopPropagation()}
            onChange={(e) => updateAttributes({ code: e.target.value })}
          />
        )}

        {((editable && (mode === 'preview' || mode === 'split')) || (!editable && !showSourceRo)) && (
          <div className="nc-mermaid-preview">
            {renderError ? (
              <div className="nc-mermaid-error" role="status">
                <strong>Syntax issue:</strong> {renderError}
              </div>
            ) : svgHtml ? (
              <div className="nc-mermaid-svg" dangerouslySetInnerHTML={{ __html: svgHtml }} />
            ) : (
              <div className="nc-mono-meta">Switch to Code or choose a template to author diagram.</div>
            )}
          </div>
        )}
      </div>
    </NodeViewWrapper>
  );
}

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    mermaidBlock: {
      insertMermaidBlock: (code?: string) => ReturnType;
    };
  }
}

export const MermaidBlockExtension = Node.create({
  name: 'mermaidBlock',
  group: 'block',
  atom: true,

  addAttributes() {
    return {
      code: {
        default: MERMAID_TEMPLATES[0]?.code ?? 'flowchart TD\n  A[Start] --> B[End]',
        parseHTML: (el) => (el as HTMLElement).getAttribute('data-code') || '',
        renderHTML: (attrs) => ({ 'data-code': String(attrs.code ?? '') }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="mermaid-block"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'mermaid-block' })];
  },

  addCommands() {
    return {
      insertMermaidBlock:
        (code = MERMAID_TEMPLATES[0]?.code ?? 'flowchart TD\n  A[Start] --> B[End]') =>
        ({ commands }) =>
          commands.insertContent({ type: this.name, attrs: { code } }),
    };
  },

  addInputRules() {
    return [
      replaceParagraphInputRule({
        find: /^```mermaid\s$/,
        createNode: () =>
          this.type.create({
            code: MERMAID_TEMPLATES[0]?.code ?? 'flowchart TD\n  A[Start] --> B[End]',
          }),
      }),
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(MermaidBlockView);
  },
});
