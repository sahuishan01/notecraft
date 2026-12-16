import { describe, it, expect } from 'vitest';
import { markdownToTiptapJson, sanitizeFilename, tiptapJsonToMarkdown } from './exportHelpers';

describe('plugin-export helpers', () => {
  it('converts TipTap JSON to clean Markdown', () => {
    const md = tiptapJsonToMarkdown({
      type: 'doc',
      content: [
        { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Plan' }] },
        {
          type: 'taskList',
          content: [
            {
              type: 'taskItem',
              attrs: { checked: true },
              content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Ship plugin' }] }],
            },
          ],
        },
      ],
    });
    expect(md).toContain('## Plan');
    expect(md).toContain('- [x] Ship plugin');
  });

  it('parses Markdown heading and task into TipTap JSON', () => {
    const parsed = markdownToTiptapJson('# My Note\n\n- [ ] Do thing\nHello');
    expect(parsed.title).toBe('My Note');
    expect(Array.isArray(parsed.content.content)).toBe(true);
    expect(sanitizeFilename('My Note / v1!')).toBe('My-Note-v1');
  });

  it('round-trips callouts, toggles, math, mermaid, and attachment blocks', () => {
    const md = tiptapJsonToMarkdown({
      type: 'doc',
      content: [
        { type: 'callout', attrs: { variant: 'warning' }, content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Careful' }] }] },
        {
          type: 'toggleBlock',
          attrs: { open: true },
          content: [
            { type: 'toggleSummary', content: [{ type: 'text', text: 'Summary' }] },
            { type: 'toggleContent', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Inner' }] }] },
          ],
        },
        { type: 'paragraph', content: [{ type: 'inlineMath', attrs: { latex: 'x^2' } }] },
        { type: 'mathBlock', attrs: { latex: 'a+b=c' } },
        { type: 'mermaidBlock', attrs: { code: 'flowchart TD\nA-->B' } },
        { type: 'imageAttachment', attrs: { alt: 'Diagram', src: '/api/v1/attachments/1' } },
        { type: 'fileAttachment', attrs: { filename: 'doc.pdf', src: '/api/v1/attachments/2' } },
      ],
    });

    expect(md).toContain('> [!WARNING]');
    expect(md).toContain('<summary>Summary</summary>');
    expect(md).toContain('$x^2$');
    expect(md).toContain('$$\na+b=c\n$$');
    expect(md).toContain('```mermaid\nflowchart TD\nA-->B\n```');
    expect(md).toContain('![Diagram](/api/v1/attachments/1)');
    expect(md).toContain('[doc.pdf](/api/v1/attachments/2)');

    const imported = markdownToTiptapJson('# Exported\n\n> [!TIP]\n> Fast path\n\n```mermaid\nA-->B\n```\n\n$$\nx=1\n$$');
    const nodes = imported.content.content as Array<{ type: string }>;
    expect(nodes.map((n) => n.type)).toEqual(['callout', 'mermaidBlock', 'mathBlock']);
  });
});
