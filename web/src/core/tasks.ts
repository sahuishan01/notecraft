import type { Item } from '../sdk';
import type { WorkspaceLockStatus } from './api';

export interface ExtractedTask {
  itemId: string;
  itemTitle: string;
  workspaceId: string | null;
  workspaceTitle: string;
  taskIndex: number;
  text: string;
  checked: boolean;
  readOnly: boolean;
}

interface TipTapNode {
  type?: unknown;
  text?: unknown;
  attrs?: Record<string, unknown>;
  content?: unknown[];
  [key: string]: unknown;
}

function resolveWorkspaceInfo(
  itemsById: Map<string, Item>,
  item: Item,
): { workspaceId: string | null; workspaceTitle: string } {
  let cursor: Item | undefined = item;
  const visited = new Set<string>();
  for (let i = 0; i < 32 && cursor; i++) {
    if (cursor.type === 'workspace') {
      return {
        workspaceId: cursor.id,
        workspaceTitle: cursor.title.trim() || 'Workspace',
      };
    }
    if (!cursor.parent_id || visited.has(cursor.id)) break;
    visited.add(cursor.id);
    cursor = itemsById.get(cursor.parent_id);
  }
  return { workspaceId: null, workspaceTitle: 'General' };
}

function collectNodeText(node: unknown): string {
  if (!node || typeof node !== 'object') return '';
  const n = node as TipTapNode;
  if (n.type === 'text' && typeof n.text === 'string') return n.text;
  if (n.type === 'hardBreak') return ' ';
  if (!Array.isArray(n.content)) return '';
  return n.content.map(collectNodeText).join('');
}

export function extractUnlockedTasks(
  items: Item[],
  itemsById: Map<string, Item>,
  workspaceLocks: Record<string, WorkspaceLockStatus>,
): ExtractedTask[] {
  const out: ExtractedTask[] = [];
  for (const item of items) {
    if (
      item.is_archived ||
      item.type === 'workspace' ||
      item.type === 'folder' ||
      item.type === 'record'
    ) {
      continue;
    }
    const { workspaceId, workspaceTitle } = resolveWorkspaceInfo(itemsById, item);
    if (workspaceId) {
      const lock = workspaceLocks[workspaceId];
      if (lock?.is_locked && !lock.is_unlocked) {
        continue;
      }
    }
    let idx = 0;
    const visit = (node: unknown) => {
      if (!node || typeof node !== 'object') return;
      const n = node as TipTapNode;
      if (n.type === 'taskItem') {
        const checked = Boolean(n.attrs?.checked);
        const text = collectNodeText(n).replace(/\s+/g, ' ').trim() || '(Untitled task)';
        out.push({
          itemId: item.id,
          itemTitle: item.title.trim() || 'Untitled Note',
          workspaceId,
          workspaceTitle,
          taskIndex: idx,
          text,
          checked,
          readOnly: item.access_role === 'view',
        });
        idx += 1;
        // Still traverse nested taskLists if any exist inside children
      }
      if (Array.isArray(n.content)) {
        for (const child of n.content) {
          visit(child);
        }
      }
    };
    visit(item.content);
  }
  return out;
}

export function toggleTaskInTipTapContent(
  content: Record<string, unknown>,
  targetTaskIndex: number,
  nextChecked?: boolean,
): Record<string, unknown> | null {
  let seen = 0;
  let updated = false;

  const cloneNode = (node: unknown): unknown => {
    if (!node || typeof node !== 'object') return node;
    const n = node as TipTapNode;
    let nextAttrs = n.attrs;
    if (n.type === 'taskItem') {
      const curIdx = seen;
      seen += 1;
      if (curIdx === targetTaskIndex) {
        const curChecked = Boolean(n.attrs?.checked);
        nextAttrs = { ...(n.attrs ?? {}), checked: nextChecked ?? !curChecked };
        updated = true;
      }
    }
    const nextContent = Array.isArray(n.content) ? n.content.map(cloneNode) : n.content;
    return {
      ...n,
      ...(nextAttrs !== undefined ? { attrs: nextAttrs } : {}),
      ...(nextContent !== undefined ? { content: nextContent } : {}),
    };
  };

  const cloned = cloneNode(content);
  if (!updated || !cloned || typeof cloned !== 'object') {
    return null;
  }
  return cloned as Record<string, unknown>;
}

export function extractPlainSearchText(content: Record<string, unknown>): string {
  const parts: string[] = [];
  const walk = (node: unknown) => {
    if (!node || typeof node !== 'object') return;
    const n = node as TipTapNode;
    if (n.type === 'text' && typeof n.text === 'string') {
      parts.push(n.text);
      return;
    }
    if (Array.isArray(n.content)) {
      for (const child of n.content) walk(child);
      parts.push('\n');
    }
  };
  walk(content);
  return parts.join('').trim();
}
