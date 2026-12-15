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
});
