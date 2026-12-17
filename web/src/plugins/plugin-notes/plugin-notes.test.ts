import { Fragment, createElement } from 'react';
import { describe, it, expect, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { extractInlineTags, extractWikilinkTitles, resolveWikilinkIds } from './wikilinkParser';
import { detectSlashQuery, filterSlashCommands, SLASH_COMMANDS } from './slashCommands';
import { computeWordStats, extractOutlineFromDoc } from './outlineStore';
import { formatDuration, formatFileSize, resolveAttachmentUrl } from './attachmentApi';
import { NoteEditor } from './NoteEditor';
import { OutlinePanel } from './OutlinePanel';
import type { Item, PluginHostAPI } from '../../sdk';

function createMockHost(): PluginHostAPI {
  return {
    items: {
      list: async () => [],
      get: async () => {
        throw new Error('not implemented');
      },
      create: async () => {
        throw new Error('not implemented');
      },
      update: async () => {
        throw new Error('not implemented');
      },
      remove: async () => {},
      setLinks: async () => {},
      getBacklinks: async () => [],
    },
    kv: {
      get: async () => null,
      set: async () => {},
    },
    ui: {
      openItem: () => {},
      notify: () => {},
    },
    events: {
      on: () => () => {},
      emit: () => {},
    },
    registerItemType: () => {},
    registerPanel: () => {},
    registerCommand: () => {},
    registerSearchProvider: () => {},
  };
}

describe('wikilinkParser', () => {
  it('extracts unique wikilink titles and supports aliases', () => {
    const text = 'See [[Architecture]], [[architecture]], [[Design Doc|doc]], and [[]].';
    expect(extractWikilinkTitles(text)).toEqual(['Architecture', 'Design Doc']);
  });

  it('extracts unique inline #tags incl. nested tags and skips hex/numbers', () => {
    expect(extractInlineTags('Working on #Notecraft and #project/Alpha #123 #1d211f (#work)')).toEqual([
      'notecraft',
      'project/alpha',
      'work',
    ]);
  });

  it('resolves titles to matching item IDs case-insensitively', () => {
    const items: Item[] = [
      {
        id: '111',
        type: 'board',
        title: 'System Canvas',
        parent_id: null,
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
    ];
    expect(resolveWikilinkIds(['system canvas', 'Missing'], items)).toEqual(['111']);
  });
});

describe('slashCommands & utilities', () => {
  beforeEach(() => {
    window.history.replaceState(null, '', '/');
  });

  it('detects slash queries at start or after space and ignores URLs', () => {
    expect(detectSlashQuery('/', 1)).toEqual({ from: 0, to: 1, query: '' });
    expect(detectSlashQuery('hello /merm', 11)).toEqual({ from: 6, to: 11, query: 'merm' });
    expect(detectSlashQuery('https://example.com/path', 24)).toBeNull();
  });

  it('filters rich block slash commands by keyword', () => {
    expect(filterSlashCommands(SLASH_COMMANDS, 'katex').some((c) => c.id === 'mathBlock')).toBe(true);
    expect(filterSlashCommands(SLASH_COMMANDS, 'diagram').some((c) => c.id === 'mermaid')).toBe(true);
    expect(filterSlashCommands(SLASH_COMMANDS, 'voice').some((c) => c.id === 'audio')).toBe(true);
  });

  it('extracts headings for outline and computes word counts', () => {
    const headings = extractOutlineFromDoc({
      type: 'doc',
      content: [
        { type: 'heading', attrs: { level: 1 }, content: [{ type: 'text', text: 'Overview' }] },
        {
          type: 'callout',
          attrs: { variant: 'note' },
          content: [{ type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Nested Tip' }] }],
        },
        { type: 'heading', attrs: { level: 3 }, content: [{ type: 'text', text: 'Details' }] },
      ],
    });
    expect(headings).toEqual([
      { index: 0, level: 1, text: 'Overview' },
      { index: 1, level: 2, text: 'Nested Tip' },
      { index: 2, level: 3, text: 'Details' },
    ]);
    expect(computeWordStats('One two  three')).toEqual({ words: 3, chars: 14 });
    expect(formatFileSize(1536)).toBe('1.5 KB');
    expect(formatDuration(125)).toBe('2:05');
  });

  it('rewrites attachment URLs cleanly inside public share routes and rejects unsafe URLs', () => {
    expect(resolveAttachmentUrl('/api/v1/attachments/abc-123')).toBe('/api/v1/attachments/abc-123');
    expect(resolveAttachmentUrl('javascript:alert(1)')).toBe('');

    const token = 'a'.repeat(32);
    window.history.replaceState(null, '', `/share/${token}`);
    expect(resolveAttachmentUrl('/api/v1/attachments/abc-123')).toBe(
      `/api/v1/public/items/${token}/attachments/abc-123`,
    );
  });
});

describe('NoteEditor & OutlinePanel rich blocks', () => {
  it('renders Callout, Toggle, InlineMath, MathBlock, Mermaid, Image, File/PDF, and Audio blocks', async () => {
    const note: Item = {
      id: 'note-rich-1',
      type: 'note',
      title: 'Rich Note',
      parent_id: null,
      properties: {},
      content: {
        type: 'doc',
        content: [
          { type: 'heading', attrs: { level: 1 }, content: [{ type: 'text', text: 'Architecture' }] },
          {
            type: 'paragraph',
            content: [
              { type: 'text', text: 'Energy ' },
              { type: 'inlineMath', attrs: { latex: 'E=mc^2' } },
            ],
          },
          {
            type: 'callout',
            attrs: { variant: 'tip' },
            content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Helpful hint' }] }],
          },
          {
            type: 'toggleBlock',
            attrs: { open: false },
            content: [
              { type: 'toggleSummary', content: [{ type: 'text', text: 'Expand specs' }] },
              { type: 'toggleContent', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Hidden detail' }] }] },
            ],
          },
          { type: 'mathBlock', attrs: { latex: '\\frac{1}{2}' } },
          { type: 'mermaidBlock', attrs: { code: 'flowchart TD\n  A-->B' } },
          {
            type: 'imageAttachment',
            attrs: { src: '/api/v1/attachments/img1', attachmentId: 'img1', filename: 'arch.png', sizeBytes: 2048, alt: 'System' },
          },
          {
            type: 'fileAttachment',
            attrs: { src: '/api/v1/attachments/pdf1', attachmentId: 'pdf1', filename: 'spec.pdf', mimeType: 'application/pdf', sizeBytes: 4096 },
          },
          {
            type: 'audioBlock',
            attrs: { src: '/api/v1/attachments/aud1', attachmentId: 'aud1', filename: 'memo.webm', title: 'Standup', durationSec: 45, sizeBytes: 1024 },
          },
        ],
      },
      search_text: 'Architecture Energy Helpful hint Expand specs Hidden detail',
      sort_order: 0,
      is_archived: false,
      created_at: 1,
      updated_at: 1,
    };

    const host = createMockHost();
    const { container } = render(
      createElement(
        Fragment,
        null,
        createElement(NoteEditor, { item: note, host, onChange: async () => note }),
        createElement(OutlinePanel, { activeItem: note, host }),
      ),
    );

    expect(screen.getByDisplayValue('Rich Note')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '/ Block' })).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText('Helpful hint')).toBeInTheDocument();
      expect(screen.getByText('Expand specs')).toBeInTheDocument();
      expect(container.querySelector('.katex')).toBeInTheDocument();
      expect(screen.getByText('Mermaid Diagram')).toBeInTheDocument();
      expect(screen.getByText('spec.pdf')).toBeInTheDocument();
      expect(screen.getByDisplayValue('Standup')).toBeInTheDocument();
    });

    // Toggling collapsible section updates data-open attribute
    const toggleBtn = screen.getByRole('button', { name: 'Expand section' });
    fireEvent.click(toggleBtn);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Collapse section' })).toBeInTheDocument();
    });

    // Outline sidebar displays live heading & stats
    expect(screen.getByRole('navigation', { name: 'Note outline' })).toHaveTextContent('Architecture');
  });
});
