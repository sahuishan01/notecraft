import type { Item } from '../sdk';

export interface FolderTreeNode {
  item: Item;
  children: FolderTreeNode[];
  depth: number;
}

export interface TagTreeNode {
  name: string;
  fullPath: string;
  items: Item[];
  children: TagTreeNode[];
  totalCount: number;
}

export function isContainerType(type: string): boolean {
  return type === 'folder' || type === 'workspace';
}

export function normalizeTagName(raw: string): string {
  return raw
    .trim()
    .replace(/^#+/, '')
    .replace(/\/+/g, '/')
    .replace(/^\/|\/$/g, '')
    .toLowerCase();
}

export function getManualTags(item: Item): string[] {
  const raw = item.properties?.tags;
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  for (const t of raw) {
    const norm = normalizeTagName(String(t));
    if (norm) seen.add(norm);
  }
  return [...seen].sort();
}

export function getItemTags(item: Item): string[] {
  const seen = new Set<string>(getManualTags(item));
  const inlineRaw = item.properties?.inline_tags;
  if (Array.isArray(inlineRaw)) {
    for (const t of inlineRaw) {
      const norm = normalizeTagName(String(t));
      if (norm) seen.add(norm);
    }
  }
  return [...seen].sort();
}

export function withManualTags(
  properties: Record<string, unknown>,
  tags: string[],
): Record<string, unknown> {
  const cleaned: string[] = [];
  const seen = new Set<string>();
  for (const raw of tags) {
    const norm = normalizeTagName(raw);
    if (norm && !seen.has(norm)) {
      seen.add(norm);
      cleaned.push(norm);
    }
  }
  return {
    ...properties,
    tags: cleaned,
  };
}

export function buildItemMap(items: Item[]): Map<string, Item> {
  return new Map(items.map((item) => [item.id, item]));
}

export function isDescendantOf(
  itemsById: Map<string, Item>,
  candidateId: string,
  ancestorId: string,
): boolean {
  let cursor: string | null | undefined = candidateId;
  const visited = new Set<string>();
  while (cursor) {
    if (cursor === ancestorId) return true;
    if (visited.has(cursor)) return false;
    visited.add(cursor);
    cursor = itemsById.get(cursor)?.parent_id;
  }
  return false;
}

export function getItemAncestors(itemsById: Map<string, Item>, item: Item): Item[] {
  const chain: Item[] = [];
  const visited = new Set<string>([item.id]);
  let cursor = item.parent_id;
  while (cursor) {
    if (visited.has(cursor)) break;
    visited.add(cursor);
    const parent = itemsById.get(cursor);
    if (!parent) break;
    chain.unshift(parent);
    cursor = parent.parent_id;
  }
  return chain;
}

export function getItemWorkspaceId(itemsById: Map<string, Item>, item: Item): string | null {
  if (item.type === 'workspace') return item.id;
  const ancestors = getItemAncestors(itemsById, item);
  const ws = ancestors.find((a) => a.type === 'workspace');
  return ws?.id ?? null;
}

function sortTreeItems(a: Item, b: Item): number {
  const rank = (t: string) => (t === 'workspace' ? 0 : t === 'folder' ? 1 : 2);
  const rDiff = rank(a.type) - rank(b.type);
  if (rDiff !== 0) return rDiff;
  if (a.sort_order !== b.sort_order) return a.sort_order - b.sort_order;
  return b.updated_at - a.updated_at;
}

export function buildWorkspaceTree(
  items: Item[],
  activeWorkspaceId: string | 'all',
): FolderTreeNode[] {
  const nonRecord = items.filter((i) => i.type !== 'record');
  const byId = buildItemMap(nonRecord);

  const visible =
    activeWorkspaceId === 'all'
      ? nonRecord
      : nonRecord.filter((i) => {
          if (i.id === activeWorkspaceId) return false;
          return isDescendantOf(byId, i.id, activeWorkspaceId);
        });

  const visibleSet = new Set(visible.map((i) => i.id));
  const childrenMap = new Map<string | null, Item[]>();

  for (const item of visible) {
    const rawParent = item.parent_id;
    let bucketKey: string | null;
    if (activeWorkspaceId !== 'all' && rawParent === activeWorkspaceId) {
      bucketKey = null;
    } else if (rawParent && visibleSet.has(rawParent)) {
      bucketKey = rawParent;
    } else {
      bucketKey = null;
    }
    const bucket = childrenMap.get(bucketKey) ?? [];
    bucket.push(item);
    childrenMap.set(bucketKey, bucket);
  }

  for (const bucket of childrenMap.values()) {
    bucket.sort(sortTreeItems);
  }

  const attach = (parentKey: string | null, depth: number, pathSeen: Set<string>): FolderTreeNode[] => {
    const list = childrenMap.get(parentKey) ?? [];
    const nodes: FolderTreeNode[] = [];
    for (const item of list) {
      if (pathSeen.has(item.id)) continue;
      const nextSeen = new Set(pathSeen);
      nextSeen.add(item.id);
      nodes.push({
        item,
        depth,
        children: attach(item.id, depth + 1, nextSeen),
      });
    }
    return nodes;
  };

  return attach(null, 0, new Set());
}

export function getValidParentTargets(items: Item[], movingItem: Item): Item[] {
  const byId = buildItemMap(items);
  return items
    .filter(
      (candidate) =>
        isContainerType(candidate.type) &&
        candidate.id !== movingItem.id &&
        (candidate.access_role ?? 'owner') !== 'view' &&
        !isDescendantOf(byId, candidate.id, movingItem.id),
    )
    .sort((a, b) => {
      if (a.type !== b.type) return a.type === 'workspace' ? -1 : 1;
      return a.title.localeCompare(b.title);
    });
}

export function buildTagHierarchy(items: Item[]): {
  groups: TagTreeNode[];
  untagged: Item[];
} {
  const documents = items.filter(
    (i) => i.type !== 'record' && !isContainerType(i.type),
  );
  const untagged: Item[] = [];

  interface MutableTagNode {
    name: string;
    fullPath: string;
    items: Item[];
    childMap: Map<string, MutableTagNode>;
  }
  const mutableRoots = new Map<string, MutableTagNode>();

  for (const item of documents) {
    const tags = getItemTags(item);
    if (tags.length === 0) {
      untagged.push(item);
      continue;
    }
    for (const tag of tags) {
      const parts = tag.split('/').filter(Boolean);
      if (parts.length === 0) continue;
      let map = mutableRoots;
      let path = '';
      let target: MutableTagNode | undefined;
      for (const seg of parts) {
        path = path ? `${path}/${seg}` : seg;
        let node = map.get(seg);
        if (!node) {
          node = { name: seg, fullPath: path, items: [], childMap: new Map() };
          map.set(seg, node);
        }
        target = node;
        map = node.childMap;
      }
      if (target && !target.items.some((x) => x.id === item.id)) {
        target.items.push(item);
      }
    }
  }

  const finalize = (mMap: Map<string, MutableTagNode>): TagTreeNode[] => {
    const out: TagTreeNode[] = [];
    for (const m of [...mMap.values()].sort((a, b) => a.name.localeCompare(b.name))) {
      const children = finalize(m.childMap);
      const uniqueIds = new Set(m.items.map((x) => x.id));
      const countUniqueDescendants = (nodes: TagTreeNode[]) => {
        for (const n of nodes) {
          for (const x of n.items) uniqueIds.add(x.id);
          countUniqueDescendants(n.children);
        }
      };
      countUniqueDescendants(children);
      out.push({
        name: m.name,
        fullPath: m.fullPath,
        items: [...m.items].sort((a, b) => b.updated_at - a.updated_at),
        children,
        totalCount: uniqueIds.size,
      });
    }
    return out;
  };

  return {
    groups: finalize(mutableRoots),
    untagged: untagged.sort((a, b) => b.updated_at - a.updated_at),
  };
}
