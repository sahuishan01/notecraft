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
  return nodes
    .map((n) => {
      if (n.type === 'inlineMath') {
        const latex = typeof n.attrs?.latex === 'string' ? n.attrs.latex : '';
        return latex ? `$${latex}$` : '';
      }
      return n.text ?? renderInlineText(n.content);
    })
    .join('');
}

function renderBlockNodes(nodes?: TipTapNode[]): string[] {
  if (!Array.isArray(nodes)) return [];
  const lines: string[] = [];
  for (const node of nodes) {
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
      case 'callout': {
        const variant = String(node.attrs?.variant ?? 'note').toUpperCase();
        const innerLines = renderBlockNodes(node.content)
          .join('\n\n')
          .split('\n')
          .map((l) => `> ${l}`)
          .join('\n');
        lines.push(`> [!${variant}]\n${innerLines}`);
        break;
      }
      case 'toggleBlock': {
        const summaryNode = (node.content ?? []).find((c) => c.type === 'toggleSummary');
        const contentNode = (node.content ?? []).find((c) => c.type === 'toggleContent');
        const summary = renderInlineText(summaryNode?.content) || 'Details';
        const body = renderBlockNodes(contentNode?.content).join('\n\n');
        lines.push(`<details>\n<summary>${summary}</summary>\n\n${body}\n\n</details>`);
        break;
      }
      case 'mathBlock': {
        const latex = typeof node.attrs?.latex === 'string' ? node.attrs.latex : '';
        lines.push(`$$\n${latex}\n$$`);
        break;
      }
      case 'mermaidBlock': {
        const code = typeof node.attrs?.code === 'string' ? node.attrs.code : '';
        lines.push(`\`\`\`mermaid\n${code}\n\`\`\``);
        break;
      }
      case 'imageAttachment': {
        const alt = String(node.attrs?.alt || node.attrs?.filename || 'image');
        const src = String(node.attrs?.src ?? '');
        lines.push(`![${alt}](${src})`);
        break;
      }
      case 'fileAttachment': {
        const name = String(node.attrs?.filename || 'attachment');
        const src = String(node.attrs?.src ?? '');
        lines.push(`[${name}](${src})`);
        break;
      }
      case 'audioBlock': {
        const title = String(node.attrs?.title || node.attrs?.filename || 'Audio');
        const src = String(node.attrs?.src ?? '');
        lines.push(`[${title}](${src})`);
        break;
      }
      case 'horizontalRule':
        lines.push('---');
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
  return lines;
}

export function tiptapJsonToMarkdown(doc: Record<string, unknown>): string {
  const root = doc as TipTapNode;
  if (!Array.isArray(root.content)) return '';
  return renderBlockNodes(root.content).join('\n\n').trim() + '\n';
}

export function markdownToTiptapJson(markdown: string): {
  title: string;
  content: Record<string, unknown>;
  searchText: string;
} {
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  let title = '';
  const blocks: TipTapNode[] = [];

  for (let i = 0; i < lines.length; i += 1) {
    const rawLine = lines[i] ?? '';
    const line = rawLine.trimEnd();
    if (!line.trim()) continue;

    if (line.trim().startsWith('```mermaid')) {
      const buf: string[] = [];
      i += 1;
      while (i < lines.length && !(lines[i] ?? '').trim().startsWith('```')) {
        buf.push(lines[i] ?? '');
        i += 1;
      }
      blocks.push({ type: 'mermaidBlock', attrs: { code: buf.join('\n') } });
      continue;
    }

    if (line.trim() === '$$') {
      const buf: string[] = [];
      i += 1;
      while (i < lines.length && (lines[i] ?? '').trim() !== '$$') {
        buf.push(lines[i] ?? '');
        i += 1;
      }
      blocks.push({ type: 'mathBlock', attrs: { latex: buf.join('\n') } });
      continue;
    }

    const calloutMatch = /^>\s*\[!(NOTE|TIP|WARNING|DANGER|IMPORTANT)\]\s*$/i.exec(line.trim());
    if (calloutMatch) {
      const rawVar = (calloutMatch[1] ?? 'note').toLowerCase();
      const variant = rawVar === 'important' ? 'danger' : rawVar;
      const bodyParagraphs: TipTapNode[] = [];
      while (i + 1 < lines.length && (lines[i + 1] ?? '').trimStart().startsWith('>')) {
        i += 1;
        const inner = (lines[i] ?? '').trimStart().replace(/^>\s?/, '');
        if (inner) {
          bodyParagraphs.push({ type: 'paragraph', content: [{ type: 'text', text: inner }] });
        }
      }
      blocks.push({
        type: 'callout',
        attrs: { variant },
        content: bodyParagraphs.length > 0 ? bodyParagraphs : [{ type: 'paragraph' }],
      });
      continue;
    }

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
