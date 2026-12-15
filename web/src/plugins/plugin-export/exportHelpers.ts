import type { Item } from '../../sdk';

interface TipTapNode {
  type?: string;
  attrs?: Record<string, unknown>;
  text?: string;
  content?: TipTapNode[];
}

export function sanitizeFilename(name: string): string {
  const cleaned = name
    .trim()
    .replace(/[^a-zA-Z0-9._-]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return cleaned || 'untitled';
}

function renderInlineText(nodes?: TipTapNode[]): string {
  if (!nodes) return '';
  return nodes.map((n) => n.text ?? renderInlineText(n.content)).join('');
}

export function tiptapJsonToMarkdown(doc: Record<string, unknown>): string {
  const root = doc as TipTapNode;
  if (!Array.isArray(root.content)) return '';

  const lines: string[] = [];
  for (const node of root.content) {
    switch (node.type) {
      case 'heading': {
        const level = typeof node.attrs?.level === 'number' ? node.attrs.level : 1;
        lines.push(`${'#'.repeat(Math.min(6, Math.max(1, level)))} ${renderInlineText(node.content)}`);
        break;
      }
      case 'paragraph':
        lines.push(renderInlineText(node.content));
        break;
      case 'blockquote':
        lines.push(`> ${renderInlineText(node.content)}`);
        break;
      case 'codeBlock':
        lines.push('```');
        lines.push(renderInlineText(node.content));
        lines.push('```');
        break;
      case 'bulletList':
        for (const li of node.content ?? []) {
          lines.push(`- ${renderInlineText(li.content)}`);
        }
        break;
      case 'orderedList':
        (node.content ?? []).forEach((li, idx) => {
          lines.push(`${idx + 1}. ${renderInlineText(li.content)}`);
        });
        break;
      case 'taskList':
        for (const ti of node.content ?? []) {
          const checked = ti.attrs?.checked ? 'x' : ' ';
          lines.push(`- [${checked}] ${renderInlineText(ti.content)}`);
        }
        break;
      default: {
        const fallback = renderInlineText(node.content);
        if (fallback) lines.push(fallback);
        break;
      }
    }
  }
  return lines.join('\n\n').trim() + '\n';
}

export function markdownToTiptapJson(markdown: string): {
  title: string;
  content: Record<string, unknown>;
  searchText: string;
} {
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  let title = '';
  const blocks: TipTapNode[] = [];

  for (const rawLine of lines) {
    const line = rawLine.trimEnd();
    if (!line.trim()) continue;

    const hMatch = /^(#{1,6})\s+(.*)$/.exec(line);
    if (hMatch) {
      const level = hMatch[1]?.length ?? 1;
      const text = hMatch[2] ?? '';
      if (!title && level === 1) {
        title = text;
      } else {
        blocks.push({
          type: 'heading',
          attrs: { level },
          content: [{ type: 'text', text }],
        });
      }
      continue;
    }

    const taskMatch = /^-\s+\[( |x|X)\]\s+(.*)$/.exec(line);
    if (taskMatch) {
      const checked = taskMatch[1]?.toLowerCase() === 'x';
      const text = taskMatch[2] ?? '';
      blocks.push({
        type: 'taskList',
        content: [
          {
            type: 'taskItem',
            attrs: { checked },
            content: [{ type: 'paragraph', content: [{ type: 'text', text }] }],
          },
        ],
      });
      continue;
    }

    blocks.push({
      type: 'paragraph',
      content: [{ type: 'text', text: line }],
    });
  }

  return {
    title: title || 'Imported Note',
    content: {
      type: 'doc',
      content: blocks.length > 0 ? blocks : [{ type: 'paragraph' }],
    },
    searchText: markdown.trim(),
  };
}

export function noteItemToMarkdownFile(item: Item): string {
  const body = tiptapJsonToMarkdown(item.content);
  return `# ${item.title}\n\n${body}`;
}
