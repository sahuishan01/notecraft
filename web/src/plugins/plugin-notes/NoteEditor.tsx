import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { EditorContent, useEditor, type Editor, type JSONContent } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import TaskList from '@tiptap/extension-task-list';
import TaskItem from '@tiptap/extension-task-item';
import Placeholder from '@tiptap/extension-placeholder';
import type { ItemEditorProps } from '../../sdk';
import { uploadAttachmentFile } from './attachmentApi';
import {
  AudioBlockExtension,
  FileAttachmentExtension,
  ImageAttachmentExtension,
} from './extensions/AttachmentExtensions';
import { CalloutExtension } from './extensions/CalloutExtension';
import { InlineMathExtension, MathBlockExtension } from './extensions/MathExtension';
import { MermaidBlockExtension } from './extensions/MermaidExtension';
import {
  ToggleBlockExtension,
  ToggleContentExtension,
  ToggleSummaryExtension,
} from './extensions/ToggleExtension';
import { computeWordStats, extractOutlineFromDoc, publishNoteStats } from './outlineStore';
import {
  detectSlashQuery,
  filterSlashCommands,
  SLASH_COMMANDS,
  type SlashCommandItem,
  type SlashTriggerMatch,
} from './slashCommands';
import { SlashKeyExtension, SlashMenu, type SlashKeyDelegate } from './SlashMenu';
import { extractInlineTags, extractWikilinkTitles, resolveWikilinkIds } from './wikilinkParser';

interface SlashMenuState {
  match: SlashTriggerMatch;
  position: { top: number; left: number };
}

function computeSlashMenuCoords(editor: Editor, pos: number): { top: number; left: number } {
  try {
    const coords = editor.view.coordsAtPos(pos);
    const vw = typeof window !== 'undefined' ? window.innerWidth : 800;
    const vh = typeof window !== 'undefined' ? window.innerHeight : 700;
    return {
      left: Math.max(12, Math.min(coords.left, vw - 296)),
      top: Math.max(56, Math.min(coords.bottom + 8, vh - 270)),
    };
  } catch {
    return { top: 140, left: 24 };
  }
}

export function NoteEditor({ item, host, readOnly = false, onChange }: ItemEditorProps) {
  const [title, setTitle] = useState(item.title);
  const [saving, setSaving] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [, setToolbarTick] = useState(0);
  const [slashState, setSlashState] = useState<SlashMenuState | null>(null);
  const [slashIndex, setSlashIndex] = useState(0);

  const saveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingSaveRef = useRef<(() => void) | null>(null);
  const mountedRef = useRef(true);
  const titleRef = useRef(title);
  titleRef.current = title;
  const propsRef = useRef<Record<string, unknown>>(item.properties);
  propsRef.current = item.properties;
  const editorRef = useRef<Editor | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const pendingPickKindRef = useRef<'image' | 'pdf' | 'file'>('file');

  const initialContent =
    item.content && typeof item.content === 'object' && 'type' in item.content
      ? (item.content as JSONContent)
      : { type: 'doc', content: [{ type: 'paragraph' }] };

  const filteredSlashItems = useMemo(() => {
    if (!slashState) return [];
    return filterSlashCommands(SLASH_COMMANDS, slashState.match.query);
  }, [slashState]);

  useEffect(() => {
    setSlashIndex(0);
  }, [slashState?.match.query]);

  const syncLinksAndSave = async (
    nextTitle: string,
    json: Record<string, unknown>,
    plainText: string,
  ) => {
    if (mountedRef.current) setSaving(true);
    try {
      const nextInlineTags = extractInlineTags(plainText);
      const saved = await onChange({
        title: nextTitle || 'Untitled',
        content: json,
        search_text: plainText,
        properties: {
          ...propsRef.current,
          inline_tags: nextInlineTags,
        },
      });
      propsRef.current = saved.properties;

      const titles = extractWikilinkTitles(plainText);
      if (titles.length > 0) {
        const allItems = await host.items.list();
        const targetIds = resolveWikilinkIds(titles, allItems);
        await host.items.setLinks(item.id, targetIds, 'mentions');
      } else {
        await host.items.setLinks(item.id, [], 'mentions');
      }
    } finally {
      if (mountedRef.current) setSaving(false);
    }
  };

  const handleUploadAndInsertFiles = useCallback(
    async (files: File[], targetEditor?: Editor | null) => {
      const ed = targetEditor ?? editorRef.current;
      if (!ed || readOnly || files.length === 0) return;
      setUploading(true);
      try {
        for (const file of files) {
          const uploaded = await uploadAttachmentFile(file, {
            itemId: item.id,
            filename: file.name,
            mimeType: file.type,
          });
          const isRenderableImage =
            uploaded.mime_type.startsWith('image/') && uploaded.mime_type !== 'image/svg+xml';
          if (isRenderableImage) {
            ed.chain()
              .focus()
              .insertContent({
                type: 'imageAttachment',
                attrs: {
                  src: uploaded.url,
                  attachmentId: uploaded.id,
                  filename: uploaded.filename,
                  mimeType: uploaded.mime_type,
                  sizeBytes: uploaded.size_bytes,
                  alt: '',
                  widthPct: 100,
                },
              })
              .run();
          } else if (uploaded.mime_type.startsWith('audio/')) {
            ed.chain()
              .focus()
              .insertContent({
                type: 'audioBlock',
                attrs: {
                  src: uploaded.url,
                  attachmentId: uploaded.id,
                  filename: uploaded.filename,
                  mimeType: uploaded.mime_type,
                  sizeBytes: uploaded.size_bytes,
                  title: uploaded.filename,
                },
              })
              .run();
          } else {
            ed.chain()
              .focus()
              .insertContent({
                type: 'fileAttachment',
                attrs: {
                  src: uploaded.url,
                  attachmentId: uploaded.id,
                  filename: uploaded.filename,
                  mimeType: uploaded.mime_type,
                  sizeBytes: uploaded.size_bytes,
                },
              })
              .run();
          }
        }
        host.ui.notify(
          files.length === 1 ? `Attached ${files[0]?.name}` : `Attached ${files.length} files`,
          'success',
        );
      } catch (err) {
        host.ui.notify(
          err instanceof Error ? err.message : 'Attachment upload failed',
          'error',
        );
      } finally {
        setUploading(false);
      }
    },
    [host.ui, item.id, readOnly],
  );

  const openAttachmentPicker = useCallback(
    (accept: string, kind: 'image' | 'pdf' | 'file') => {
      if (readOnly) return;
      pendingPickKindRef.current = kind;
      if (fileInputRef.current) {
        fileInputRef.current.accept = accept;
        fileInputRef.current.click();
      }
    },
    [readOnly],
  );

  const runSlashItem = useCallback(
    (cmd: SlashCommandItem, activeSlash?: SlashMenuState | null) => {
      const ed = editorRef.current;
      if (!ed) return;
      const target = activeSlash ?? slashState;
      if (target) {
        ed.chain().focus().deleteRange({ from: target.match.from, to: target.match.to }).run();
      }
      setSlashState(null);
      cmd.run(ed, { onPickAttachment: openAttachmentPicker });
    },
    [openAttachmentPicker, slashState],
  );

  const slashStateRef = useRef<SlashMenuState | null>(null);
  slashStateRef.current = slashState;
  const filteredSlashRef = useRef<SlashCommandItem[]>([]);
  filteredSlashRef.current = filteredSlashItems;
  const slashIndexRef = useRef(0);
  slashIndexRef.current = slashIndex;
  const runSlashRef = useRef(runSlashItem);
  runSlashRef.current = runSlashItem;

  const slashDelegateRef = useRef<SlashKeyDelegate>({
    onKeyDown: (event: KeyboardEvent) => {
      const active = slashStateRef.current;
      if (!active) return false;
      const items = filteredSlashRef.current;

      if (event.key === 'Escape') {
        event.preventDefault();
        setSlashState(null);
        return true;
      }
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        if (items.length > 0) {
          setSlashIndex((i) => (i + 1) % items.length);
        }
        return true;
      }
      if (event.key === 'ArrowUp') {
        event.preventDefault();
        if (items.length > 0) {
          setSlashIndex((i) => (i - 1 + items.length) % items.length);
        }
        return true;
      }
      if (event.key === 'Enter' || event.key === 'Tab') {
        const picked = items[slashIndexRef.current];
        if (picked) {
          event.preventDefault();
          runSlashRef.current(picked, active);
          return true;
        }
      }
      return false;
    },
  });

  const updateSlashDetection = (ed: Editor) => {
    if (readOnly) {
      if (slashStateRef.current) setSlashState(null);
      return;
    }
    const { selection } = ed.state;
    if (!selection.empty || !selection.$from.parent.isTextblock) {
      if (slashStateRef.current) setSlashState(null);
      return;
    }
    const $from = selection.$from;
    const textBefore = $from.parent.textBetween(0, $from.parentOffset, '\uFFFC', '\uFFFC');
    const match = detectSlashQuery(textBefore, $from.pos);
    if (!match) {
      if (slashStateRef.current) setSlashState(null);
      return;
    }
    setSlashState({
      match,
      position: computeSlashMenuCoords(ed, $from.pos),
    });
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
        placeholder: 'Type / for blocks, $$ for math, or [[Item Title]] to link...',
      }),
      CalloutExtension,
      ToggleBlockExtension,
      ToggleSummaryExtension,
      ToggleContentExtension,
      InlineMathExtension,
      MathBlockExtension,
      MermaidBlockExtension,
      ImageAttachmentExtension,
      FileAttachmentExtension,
      AudioBlockExtension.configure({
        onUpload: (file, filename, mimeType) =>
          uploadAttachmentFile(file, { itemId: item.id, filename, mimeType }),
        onNotify: (msg, level) => host.ui.notify(msg, level),
      }),
      SlashKeyExtension.configure({
        delegate: slashDelegateRef.current,
      }),
    ],
    content: initialContent,
    editorProps: {
      handlePaste: (_view, event) => {
        if (readOnly) return false;
        const files = Array.from(event.clipboardData?.files ?? []);
        if (files.length === 0) return false;
        event.preventDefault();
        void handleUploadAndInsertFiles(files, editorRef.current);
        return true;
      },
      handleDrop: (_view, event) => {
        if (readOnly) return false;
        const files = Array.from(event.dataTransfer?.files ?? []);
        if (files.length === 0) return false;
        event.preventDefault();
        void handleUploadAndInsertFiles(files, editorRef.current);
        return true;
      },
    },
    onTransaction: ({ editor: ed }) => {
      editorRef.current = ed;
      setToolbarTick((t) => t + 1);
    },
    onSelectionUpdate: ({ editor: ed }) => {
      updateSlashDetection(ed);
    },
    onUpdate: ({ editor: ed }) => {
      editorRef.current = ed;
      updateSlashDetection(ed);

      const json = ed.getJSON() as Record<string, unknown>;
      const text = ed.getText();
      publishNoteStats(item.id, {
        headings: extractOutlineFromDoc(json),
        ...computeWordStats(text),
      });

      if (readOnly) return;
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
      pendingSaveRef.current = () => {
        pendingSaveRef.current = null;
        void syncLinksAndSave(titleRef.current, json, text);
      };
      saveTimerRef.current = setTimeout(() => {
        pendingSaveRef.current?.();
      }, 450);
    },
  });

  editorRef.current = editor;

  useEffect(() => {
    const text = editor?.getText() ?? item.search_text ?? '';
    const json = (editor?.getJSON() as Record<string, unknown> | undefined) ?? item.content;
    publishNoteStats(item.id, {
      headings: extractOutlineFromDoc(json),
      ...computeWordStats(text),
    });
  }, [editor, item.id, item.content, item.search_text]);

  useEffect(() => {
    mountedRef.current = true;
    const flushPending = () => {
      if (saveTimerRef.current) {
        clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }
      pendingSaveRef.current?.();
    };
    const onVisibilityChange = () => {
      if (document.visibilityState === 'hidden') {
        flushPending();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);
    window.addEventListener('pagehide', flushPending);
    return () => {
      mountedRef.current = false;
      document.removeEventListener('visibilitychange', onVisibilityChange);
      window.removeEventListener('pagehide', flushPending);
      flushPending();
    };
  }, []);

  const handleTitleChange = (next: string) => {
    setTitle(next);
    if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    pendingSaveRef.current = () => {
      pendingSaveRef.current = null;
      const json = (editor?.getJSON() as Record<string, unknown>) ?? item.content;
      const text = editor?.getText() ?? item.search_text;
      void syncLinksAndSave(next, json, text);
    };
    saveTimerRef.current = setTimeout(() => {
      pendingSaveRef.current?.();
    }, 450);
  };

  const triggerSlashFromToolbar = () => {
    if (!editor || readOnly) return;
    const { $from } = editor.state.selection;
    const before = $from.parent.textBetween(0, $from.parentOffset, ' ', ' ');
    const prefix = before.length === 0 || /\s$/.test(before) ? '/' : ' /';
    editor.chain().focus().insertContent(prefix).run();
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
          {readOnly ? 'Read-only' : uploading ? 'Uploading...' : saving ? 'Saving...' : 'Saved'}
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
            className="nc-btn"
            title="Insert block menu (/)"
            onClick={triggerSlashFromToolbar}
          >
            / Block
          </button>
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
            className={`nc-btn ${editor.isActive('callout') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().toggleCallout('note').run()}
          >
            Callout
          </button>
          <button
            type="button"
            className={`nc-btn ${editor.isActive('toggleBlock') ? 'nc-btn-primary' : ''}`}
            onClick={() => editor.chain().insertToggleBlock('Toggle section').run()}
          >
            Toggle
          </button>
          <button
            type="button"
            className="nc-btn"
            onClick={() => editor.chain().insertMathBlock().run()}
          >
            Math
          </button>
          <button
            type="button"
            className="nc-btn"
            onClick={() => editor.chain().insertMermaidBlock().run()}
          >
            Mermaid
          </button>
          <button
            type="button"
            className="nc-btn"
            onClick={() => editor.chain().insertAudioBlock().run()}
          >
            Audio
          </button>
          <button
            type="button"
            className="nc-btn"
            disabled={uploading}
            onClick={() => openAttachmentPicker('image/*,.pdf,audio/*,*/*', 'file')}
          >
            Attach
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

      <input
        ref={fileInputRef}
        type="file"
        multiple
        style={{ display: 'none' }}
        onChange={(e) => {
          const files = Array.from(e.target.files ?? []);
          e.target.value = '';
          if (files.length > 0) {
            void handleUploadAndInsertFiles(files, editor);
          }
        }}
      />

      <div className="nc-tiptap">
        <EditorContent editor={editor} />
      </div>

      {slashState && !readOnly && (
        <SlashMenu
          items={filteredSlashItems}
          selectedIndex={slashIndex}
          position={slashState.position}
          onHover={setSlashIndex}
          onSelect={(cmd) => runSlashItem(cmd)}
          onClose={() => setSlashState(null)}
        />
      )}
    </div>
  );
}
