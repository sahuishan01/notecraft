import { useEffect, useState } from 'react';
import type { PanelProps } from '../../sdk';
import {
  computeWordStats,
  extractOutlineFromDoc,
  getPublishedNoteStats,
  scrollEditorToHeading,
  subscribeNoteStats,
  type NoteStatsSnapshot,
} from './outlineStore';

export function OutlinePanel({ activeItem }: PanelProps) {
  const [, setTick] = useState(0);

  useEffect(() => {
    return subscribeNoteStats(() => setTick((t) => t + 1));
  }, []);

  if (!activeItem || activeItem.type !== 'note') {
    return (
      <div style={{ color: 'var(--nc-text-muted)', fontSize: '12.5px' }}>
        Open a note to view its heading outline.
      </div>
    );
  }

  const live = getPublishedNoteStats(activeItem.id);
  const snapshot: NoteStatsSnapshot = live ?? {
    headings: extractOutlineFromDoc(activeItem.content),
    ...computeWordStats(activeItem.search_text || ''),
  };

  return (
    <div className="nc-outline-panel">
      {snapshot.headings.length === 0 ? (
        <div style={{ color: 'var(--nc-text-muted)', fontSize: '12.5px' }}>
          Add <code>H1</code>–<code>H3</code> headings to generate an interactive outline.
        </div>
      ) : (
        <nav aria-label="Note outline" className="nc-outline-list">
          {snapshot.headings.map((h) => (
            <button
              key={`${h.index}-${h.level}-${h.text}`}
              type="button"
              className="nc-outline-item"
              style={{ paddingLeft: `${(h.level - 1) * 12 + 8}px` }}
              onClick={() => scrollEditorToHeading(h.index)}
            >
              <span className="nc-outline-lvl">H{h.level}</span>
              <span className="nc-outline-text">{h.text}</span>
            </button>
          ))}
        </nav>
      )}

      <div className="nc-outline-stats">
        <span>{snapshot.words} words</span>
        <span>•</span>
        <span>{snapshot.chars} chars</span>
        <span>•</span>
        <span>{snapshot.headings.length} headings</span>
      </div>
    </div>
  );
}
