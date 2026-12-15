import { describe, it, expect } from 'vitest';
import { extractWikilinkTitles, resolveWikilinkIds } from './wikilinkParser';
import type { Item } from '../../sdk';

describe('wikilinkParser', () => {
  it('extracts unique wikilink titles and supports aliases', () => {
    const text = 'See [[Architecture]], [[architecture]], [[Design Doc|doc]], and [[]].';
    expect(extractWikilinkTitles(text)).toEqual(['Architecture', 'Design Doc']);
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
