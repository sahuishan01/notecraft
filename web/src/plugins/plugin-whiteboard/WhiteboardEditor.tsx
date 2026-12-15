import { useEffect, useMemo, useRef, useState } from 'react';
import { Excalidraw } from '@excalidraw/excalidraw';
import '@excalidraw/excalidraw/index.css';
import type { ItemEditorProps } from '../../sdk';
import { extractBoardSearchText, parseInitialScene, serializeScene } from './sceneHelpers';

export function WhiteboardEditor({ item, readOnly = false, onChange }: ItemEditorProps) {
  const [title, setTitle] = useState(item.title);
  const [saving, setSaving] = useState(false);
  const saveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const latestTitleRef = useRef(title);
  latestTitleRef.current = title;

  const initialScene = useMemo(() => parseInitialScene(item.content), [item.id]);
  const latestSceneRef = useRef(initialScene);

  useEffect(() => {
    return () => {
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    };
  }, []);

  const scheduleSave = (
    nextTitle: string,
    elements: readonly unknown[],
    appState: { viewBackgroundColor?: string; gridSize?: number | null },
  ) => {
    if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    const serialized = serializeScene(elements, appState);
    latestSceneRef.current = serialized;

    saveTimerRef.current = setTimeout(async () => {
      setSaving(true);
      try {
        await onChange({
          title: nextTitle || 'Untitled Board',
          content: serialized as unknown as Record<string, unknown>,
          search_text: extractBoardSearchText(serialized.elements),
        });
      } finally {
        setSaving(false);
      }
    }, 700);
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100%' }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '8px 16px',
          borderBottom: '1px solid var(--nc-border)',
          background: 'var(--nc-surface)',
          gap: '12px',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px', flex: 1 }}>
          <span className="nc-mono-label">Board</span>
          <input
            className="nc-input"
            readOnly={readOnly}
            style={{ fontWeight: 600, minWidth: '220px' }}
            value={title}
            onChange={(e) => {
              const next = e.target.value;
              setTitle(next);
              scheduleSave(next, latestSceneRef.current.elements, latestSceneRef.current.appState);
            }}
          />
        </div>
        <span className="nc-mono-label">{saving ? 'Saving...' : 'Saved'}</span>
      </div>

      <div style={{ flex: 1, minHeight: 0, position: 'relative' }}>
        <Excalidraw
          theme="dark"
          viewModeEnabled={readOnly}
          initialData={{
            elements: initialScene.elements as never,
            appState: initialScene.appState as never,
          }}
          onChange={(elements, appState) => {
            if (readOnly) return;
            scheduleSave(latestTitleRef.current, elements, {
              viewBackgroundColor: appState.viewBackgroundColor,
              gridSize: appState.gridSize,
            });
          }}
        />
      </div>
    </div>
  );
}
