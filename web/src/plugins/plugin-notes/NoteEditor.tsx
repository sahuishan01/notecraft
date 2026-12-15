import { useEffect, useRef, useState } from 'react';
import { EditorContent, useEditor, type JSONContent } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import TaskList from '@tiptap/extension-task-list';
import TaskItem from '@tiptap/extension-task-item';
import Placeholder from '@tiptap/extension-placeholder';
import Link from '@tiptap/extension-link';
import type { ItemEditorProps } from '../../sdk';
import { extractWikilinkTitles, resolveWikilinkIds } from './wikilinkParser';

export function NoteEditor({ item, host, readOnly = false, onChange }: ItemEditorProps) {
  const [title, setTitle] = useState(item.title);
  const [saving, setSaving] = useState(false);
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
      StarterKit,
      TaskList,
      TaskItem.configure({ nested: true }),
      Placeholder.configure({
        placeholder: 'Write something, or type [[Item Title]] to link...',
      }),
      Link.configure({ openOnClick: false }),
    ],
    content: initialContent,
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
    <div style={{ maxWidth: '820px', width: '100%', margin: '0 auto', padding: '24px 32px' }}>
      <div
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
          marginBottom: '10px',
        }}
      >
        <span className="nc-mono-label">Note</span>
        <span className="nc-mono-label">{saving ? 'Saving...' : 'Saved'}</span>
      </div>

      <input
        className="nc-input"
        readOnly={readOnly}
        style={{
          width: '100%',
          fontSize: '26px',
          fontWeight: 700,
          border: 'none',
          background: 'transparent',
          padding: '4px 0',
          marginBottom: '12px',
        }}
        value={title}
        placeholder="Untitled Note"
        onChange={(e) => handleTitleChange(e.target.value)}
      />

      {editor && !readOnly && (
        <div
          style={{
            display: 'flex',
            flexWrap: 'wrap',
            gap: '6px',
            paddingBottom: '12px',
            marginBottom: '12px',
            borderBottom: '1px solid var(--nc-border)',
          }}
        >
          <button
            type="button"
            className={`nc-btn ${editor.isActive('heading', { level: 1 }) ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleHeading({ level: 1 }).run()}
          >
            H1
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('heading', { level: 2 }) ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleHeading({ level: 2 }).run()}
          >
            H2
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('bold') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleBold().run()}
          >
            Bold
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('italic') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleItalic().run()}
          >
            Italic
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('bulletList') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleBulletList().run()}
          >
            List
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('taskList') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleTaskList().run()}
          >
            Checklist
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('codeBlock') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleCodeBlock().run()}
          >
            Code
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('blockquote') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().focus().toggleBlockquote().run()}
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
