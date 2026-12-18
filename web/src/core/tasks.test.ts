import { describe, expect, it } from 'vitest';
import type { Item } from '../sdk';
import { buildItemMap } from './hierarchy';
import { extractUnlockedTasks, toggleTaskInTipTapContent } from './tasks';

function makeItem(overrides: Partial<Item> & Pick<Item, 'id' | 'type' | 'title'>): Item {
  return {
    parent_id: null,
    owner_id: 'u1',
    owner_username: 'ishan',
    access_role: 'owner',
    properties: {},
    content: {},
    search_text: '',
    sort_order: 0,
    is_archived: false,
    created_at: 1,
    updated_at: 1,
    ...overrides,
  };
}

describe('tasks helper', () => {
  it('extracts unlocked tasks only and toggles target task immutably', () => {
    const wsOpen = makeItem({ id: 'ws-open', type: 'workspace', title: 'Work' });
    const wsLocked = makeItem({ id: 'ws-lock', type: 'workspace', title: 'Private' });
    const richDoc: Record<string, unknown> = {
      type: 'doc',
      content: [
        { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Sprint' }] },
        {
          type: 'taskList',
          content: [
            {
              type: 'taskItem',
              attrs: { checked: false },
              content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Ship OTA' }] }],
            },
            {
              type: 'taskItem',
              attrs: { checked: true },
              content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Sign APK' }] }],
            },
          ],
        },
        { type: 'callout', attrs: { variant: 'tip', title: 'Keep intact' }, content: [] },
      ],
    };
    const nOpen = makeItem({
      id: 'n-open',
      type: 'note',
      title: 'Release',
      parent_id: 'ws-open',
      content: richDoc,
    });
    const nSecret = makeItem({
      id: 'n-secret',
      type: 'note',
      title: 'Secrets',
      parent_id: 'ws-lock',
      content: {
        type: 'doc',
        content: [
          {
            type: 'taskList',
            content: [
              {
                type: 'taskItem',
                attrs: { checked: false },
                content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Hidden task' }] }],
              },
            ],
          },
        ],
      },
    });

    const items = [wsOpen, wsLocked, nOpen, nSecret];
    const map = buildItemMap(items);
    const locks = {
      'ws-lock': {
        workspace_id: 'ws-lock',
        title: 'Private',
        is_owner: true,
        is_locked: true,
        is_unlocked: false,
        unlocked_until: null,
      },
    };

    const tasks = extractUnlockedTasks(items, map, locks);
    expect(tasks).toHaveLength(2);
    expect(tasks.some((t) => t.itemId === 'n-secret')).toBe(false);
    expect(tasks[0]).toMatchObject({
      itemId: 'n-open',
      workspaceTitle: 'Work',
      taskIndex: 0,
      text: 'Ship OTA',
      checked: false,
    });
    expect(tasks[1]).toMatchObject({
      itemId: 'n-open',
      taskIndex: 1,
      text: 'Sign APK',
      checked: true,
    });

    const next = toggleTaskInTipTapContent(richDoc, 0);
    expect(next).not.toBeNull();
    const afterTasks = extractUnlockedTasks(
      [wsOpen, { ...nOpen, content: next! }],
      map,
      locks,
    );
    expect(afterTasks[0]?.checked).toBe(true);
    expect(afterTasks[1]?.checked).toBe(true);
    // Original callout node preserved intact
    expect((next?.content as Array<{ type: string }> | undefined)?.[2]?.type).toBe('callout');
    // Original input remains untouched
    expect(
      (richDoc.content as Array<{ content?: Array<{ attrs?: { checked?: boolean } }> }> | undefined)?.[1]
        ?.content?.[0]?.attrs?.checked,
    ).toBe(false);
  });
});
