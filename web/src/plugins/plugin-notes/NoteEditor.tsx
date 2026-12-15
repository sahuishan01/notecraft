import { useEffect, useRef, useState } from 'react';
import { EditorContent, useEditor, type JSONContent } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import TaskList from '@tiptap/extension-task-list';
import TaskItem from '@tiptap/extension-task-item';
import Placeholder from '@tiptap/extension-placeholder';
import type { ItemEditorProps } from '../../sdk';
import { extractWikilinkTitles, resolveWikilinkIds } from './wikilinkParser';

export function NoteEditor({ item, host, readOnly = false, onChange }: ItemEditorProps) {
  const [title, setTitle] = useState(item.title);
  const [saving, setSaving] = useState(false);
  const [, setToolbarTick] = useState(0);
  const saveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const titleRef = useRef(title);
  titleRef.current = title;

  const initialContent =
    item.content && typeof item.content === 'object' && 'type' in item.content
      ? (item.content as JSONContent)
      : { type: 'doc', content: [{ type: 'paragraph' }] };

  const syncLinksAndSave = async (
    nextTitle: string,
    json: Record<string, unknown>,
    plainText: string,
  ) => {
    setSaving(true);
    try {
      await onChange({
        title: nextTitle || 'Untitled',
        content: json,
        search_text: plainText,
      });

      const titles = extractWikilinkTitles(plainText);
      if (titles.length > 0) {
        const allItems = await host.items.list();
        const targetIds = resolveWikilinkIds(titles, allItems);
        await host.items.setLinks(item.id, targetIds, 'mentions');
      } else {
        await host.items.setLinks(item.id, [], 'mentions');
      }
    } finally {
      setSaving(false);
    }
  };

  const editor = useEditor({
    editable: !readOnly,
    extensions: [
      StarterKit.configure({
        link: { openOnClick: false },
      }),
      TaskList,
      TaskItem.configure({ nested: true }),
      Placeholder.configure({
        placeholder: 'Write something, or type [[Item Title]] to link...',
      }),
    ],
    content: initialContent,
    onTransaction: () => {
      setToolbarTick((t) => t + 1);
    },
    onUpdate: ({ editor: ed }) => {
      if (readOnly) return;
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
      const json = ed.getJSON() as Record<string, unknown>;
      const text = ed.getText();
      saveTimerRef.current = setTimeout(() => {
        void syncLinksAndSave(titleRef.current, json, text);
      }, 450);
    },
  });

  useEffect(() => {
    return () => {
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    };
  }, []);

  const handleTitleChange = (next: string) => {
    setTitle(next);
    if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    saveTimerRef.current = setTimeout(() => {
      const json = (editor?.getJSON() as Record<string, unknown>) ?? item.content;
      const text = editor?.getText() ?? item.search_text;
      void syncLinksAndSave(next, json, text);
    }, 450);
  };

  return (
    <div className="nc-note-container">
      <div
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
          marginBottom: '6px',
        }}
      >
        <span className="nc-mono-meta">Note</span>
        <span className="nc-mono-meta" aria-live="polite">
          {readOnly ? 'Read-only' : saving ? 'Saving...' : 'Saved'}
        </span>
      </div>

      <input
        className="nc-note-title"
        readOnly={readOnly}
        value={title}
        placeholder="Untitled Note"
        aria-label="Note title"
        onChange={(e) => handleTitleChange(e.target.value)}
      />

      {editor && !readOnly && (
        <div
          className="nc-editor-toolbar"
          role="toolbar"
          aria-label="Formatting"
          onMouseDown={(e) => e.preventDefault()}
        >
          <button
            type="button"
            className={`nc-btn ${editor.isActive('heading', { level: 1 }) ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleHeading({ level: 1 }).run()}
          >
            H1
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('heading', { level: 2 }) ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleHeading({ level: 2 }).run()}
          >
            H2
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('bold') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleBold().run()}
          >
            Bold
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('italic') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleItalic().run()}
          >
            Italic
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('bulletList') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleBulletList().run()}
          >
            List
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('taskList') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleTaskList().run()}
          >
            Checklist
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('codeBlock') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleCodeBlock().run()}
          >
            Code
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('blockquote') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleBlockquote().run()}
          >
            Quote
          </button>
        </div>
      )}

      <div className="nc-tiptap">
        <EditorContent editor={editor} />
      </div>
    </div>
  );
}
