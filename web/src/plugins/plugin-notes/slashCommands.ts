import type { Editor } from '@tiptap/core';
import type { CalloutVariant } from './extensions/CalloutExtension';

export interface SlashTriggerMatch {
  from: number;
  to: number;
  query: string;
}

export interface SlashActionCallbacks {
  onPickAttachment: (accept: string, kind: 'image' | 'pdf' | 'file') => void;
}

export interface SlashCommandItem {
  id: string;
  label: string;
  description: string;
  badge: string;
  keywords: string[];
  run: (editor: Editor, callbacks: SlashActionCallbacks) => void;
}

export function detectSlashQuery(textBeforeCursor: string, cursorPos: number): SlashTriggerMatch | null {
  const match = /(?:^|\s)\/([a-zA-Z0-9_-]{0,24})$/.exec(textBeforeCursor);
  if (!match) return null;
  const query = match[1] ?? '';
  const slashLen = query.length + 1;
  return {
    from: cursorPos - slashLen,
    to: cursorPos,
    query,
  };
}

export function filterSlashCommands(commands: SlashCommandItem[], query: string): SlashCommandItem[] {
  const q = query.trim().toLowerCase();
  if (!q) return commands;
  return commands.filter(
    (cmd) =>
      cmd.label.toLowerCase().includes(q) ||
      cmd.description.toLowerCase().includes(q) ||
      cmd.keywords.some((k) => k.toLowerCase().includes(q)),
  );
}

function insertCalloutCmd(editor: Editor, variant: CalloutVariant): void {
  editor
    .chain()
    .focus()
    .insertContent({
      type: 'callout',
      attrs: { variant },
      content: [{ type: 'paragraph' }],
    })
    .run();
}

export const SLASH_COMMANDS: SlashCommandItem[] = [
  {
    id: 'heading1',
    label: 'Heading 1',
    description: 'Large section title',
    badge: 'H1',
    keywords: ['h1', 'title', 'header'],
    run: (editor) => editor.chain().focus().toggleHeading({ level: 1 }).run(),
  },
  {
    id: 'heading2',
    label: 'Heading 2',
    description: 'Medium subsection heading',
    badge: 'H2',
    keywords: ['h2', 'subtitle', 'header'],
    run: (editor) => editor.chain().focus().toggleHeading({ level: 2 }).run(),
  },
  {
    id: 'heading3',
    label: 'Heading 3',
    description: 'Compact heading',
    badge: 'H3',
    keywords: ['h3', 'subheading'],
    run: (editor) => editor.chain().focus().toggleHeading({ level: 3 }).run(),
  },
  {
    id: 'taskList',
    label: 'Checklist',
    description: 'Interactive to-do list',
    badge: '☑',
    keywords: ['todo', 'task', 'check'],
    run: (editor) => editor.chain().focus().toggleTaskList().run(),
  },
  {
    id: 'bulletList',
    label: 'Bullet List',
    description: 'Unordered list items',
    badge: '•',
    keywords: ['ul', 'list', 'bullets'],
    run: (editor) => editor.chain().focus().toggleBulletList().run(),
  },
  {
    id: 'orderedList',
    label: 'Numbered List',
    description: 'Step-by-step ordered list',
    badge: '1.',
    keywords: ['ol', 'numbers', 'steps'],
    run: (editor) => editor.chain().focus().toggleOrderedList().run(),
  },
  {
    id: 'toggleBlock',
    label: 'Toggle Section',
    description: 'Collapsible details container',
    badge: '▸',
    keywords: ['collapse', 'accordion', 'details', 'fold'],
    run: (editor) => editor.chain().focus().insertToggleBlock('Toggle section').run(),
  },
  {
    id: 'calloutNote',
    label: 'Callout (Note)',
    description: 'Highlighted info box',
    badge: 'i',
    keywords: ['callout', 'info', 'box', 'admonition'],
    run: (editor) => insertCalloutCmd(editor, 'note'),
  },
  {
    id: 'calloutTip',
    label: 'Callout (Tip)',
    description: 'Helpful tip highlight box',
    badge: '✦',
    keywords: ['callout', 'tip', 'hint'],
    run: (editor) => insertCalloutCmd(editor, 'tip'),
  },
  {
    id: 'calloutWarning',
    label: 'Callout (Warning)',
    description: 'Caution notice block',
    badge: '!',
    keywords: ['callout', 'warn', 'caution', 'alert'],
    run: (editor) => insertCalloutCmd(editor, 'warning'),
  },
  {
    id: 'calloutDanger',
    label: 'Callout (Danger)',
    description: 'Critical warning block',
    badge: '×',
    keywords: ['callout', 'danger', 'error', 'important'],
    run: (editor) => insertCalloutCmd(editor, 'danger'),
  },
  {
    id: 'mermaid',
    label: 'Mermaid Diagram',
    description: 'Flowchart, sequence, or mindmap diagram',
    badge: '◇',
    keywords: ['diagram', 'chart', 'flowchart', 'sequence', 'mindmap', 'svg'],
    run: (editor) => editor.chain().focus().insertMermaidBlock().run(),
  },
  {
    id: 'mathBlock',
    label: 'Math Block (LaTeX)',
    description: 'Display equation via KaTeX',
    badge: '∑',
    keywords: ['latex', 'katex', 'formula', 'equation', 'math'],
    run: (editor) => editor.chain().focus().insertMathBlock().run(),
  },
  {
    id: 'inlineMath',
    label: 'Inline Math',
    description: 'Inline LaTeX formula chip',
    badge: '𝑓x',
    keywords: ['latex', 'math', 'inline', 'formula'],
    run: (editor) => editor.chain().focus().insertInlineMath('x^2 + y^2 = z^2').run(),
  },
  {
    id: 'audio',
    label: 'Audio Recorder',
    description: 'Record a voice memo or attach audio',
    badge: '♪',
    keywords: ['voice', 'mic', 'record', 'sound', 'audio'],
    run: (editor) => editor.chain().focus().insertAudioBlock().run(),
  },
  {
    id: 'image',
    label: 'Image',
    description: 'Upload and embed an image',
    badge: 'IMG',
    keywords: ['photo', 'picture', 'png', 'jpg', 'screenshot'],
    run: (_editor, cb) => cb.onPickAttachment('image/*', 'image'),
  },
  {
    id: 'pdf',
    label: 'PDF Document',
    description: 'Attach and preview a PDF inline',
    badge: 'PDF',
    keywords: ['document', 'paper', 'ebook'],
    run: (_editor, cb) => cb.onPickAttachment('.pdf,application/pdf', 'pdf'),
  },
  {
    id: 'file',
    label: 'File Attachment',
    description: 'Attach any downloadable file',
    badge: '📎',
    keywords: ['upload', 'attachment', 'zip', 'binary'],
    run: (_editor, cb) => cb.onPickAttachment('*/*', 'file'),
  },
  {
    id: 'codeBlock',
    label: 'Code Block',
    description: 'Monospace fenced code block',
    badge: '</>',
    keywords: ['code', 'snippet', 'pre'],
    run: (editor) => editor.chain().focus().toggleCodeBlock().run(),
  },
  {
    id: 'blockquote',
    label: 'Quote',
    description: 'Quoted text block',
    badge: '❝',
    keywords: ['cite', 'blockquote'],
    run: (editor) => editor.chain().focus().toggleBlockquote().run(),
  },
  {
    id: 'divider',
    label: 'Divider',
    description: 'Horizontal section rule',
    badge: '—',
    keywords: ['hr', 'line', 'separator'],
    run: (editor) => editor.chain().focus().setHorizontalRule().run(),
  },
];
