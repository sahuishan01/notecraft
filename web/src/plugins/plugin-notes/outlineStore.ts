export interface OutlineHeading {
  index: number;
  level: number;
  text: string;
}

export interface NoteStatsSnapshot {
  headings: OutlineHeading[];
  words: number;
  chars: number;
}

interface TipTapLikeNode {
  type?: string;
  attrs?: Record<string, unknown>;
  text?: string;
  content?: TipTapLikeNode[];
}

function collectPlainText(nodes?: TipTapLikeNode[]): string {
  if (!Array.isArray(nodes)) return '';
  return nodes
    .map((n) => {
      if (typeof n.text === 'string') return n.text;
      if (n.type === 'inlineMath' && typeof n.attrs?.latex === 'string') return n.attrs.latex;
      return collectPlainText(n.content);
    })
    .join(' ')
    .replace(/\s+/g, ' ')
    .trim();
}

export function extractOutlineFromDoc(doc: Record<string, unknown>): OutlineHeading[] {
  const headings: OutlineHeading[] = [];

  const walk = (node: TipTapLikeNode) => {
    if (node.type === 'heading') {
      const levelRaw = node.attrs?.level;
      const level = typeof levelRaw === 'number' ? Math.min(6, Math.max(1, levelRaw)) : 1;
      const text = collectPlainText(node.content) || 'Untitled heading';
      headings.push({
        index: headings.length,
        level,
        text,
      });
    }
    if (Array.isArray(node.content)) {
      for (const child of node.content) {
        walk(child);
      }
    }
  };

  walk(doc as TipTapLikeNode);
  return headings;
}

export function computeWordStats(plainText: string): { words: number; chars: number } {
  const trimmed = plainText.trim();
  const words = trimmed ? trimmed.split(/\s+/).length : 0;
  return { words, chars: plainText.length };
}

const snapshots = new Map<string, NoteStatsSnapshot>();
const listeners = new Set<() => void>();

export function publishNoteStats(itemId: string, snapshot: NoteStatsSnapshot): void {
  snapshots.set(itemId, snapshot);
  for (const fn of [...listeners]) {
    fn();
  }
}

export function getPublishedNoteStats(itemId: string): NoteStatsSnapshot | null {
  return snapshots.get(itemId) ?? null;
}

export function subscribeNoteStats(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function scrollEditorToHeading(headingIndex: number): void {
  if (typeof document === 'undefined') return;
  const headingEls = document.querySelectorAll('.nc-tiptap .ProseMirror h1, .nc-tiptap .ProseMirror h2, .nc-tiptap .ProseMirror h3, .nc-tiptap .ProseMirror h4, .nc-tiptap .ProseMirror h5, .nc-tiptap .ProseMirror h6');
  const target = headingEls.item(headingIndex) as HTMLElement | null;
  if (!target) return;
  target.scrollIntoView({ behavior: 'smooth', block: 'center' });
  target.classList.add('nc-heading-flash');
  window.setTimeout(() => {
    target.classList.remove('nc-heading-flash');
  }, 1100);
}
