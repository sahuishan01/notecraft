import { Extension } from '@tiptap/core';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import type { SlashCommandItem } from './slashCommands';

export interface SlashKeyDelegate {
  onKeyDown: (event: KeyboardEvent) => boolean;
}

export const SlashKeyExtension = Extension.create<{ delegate: SlashKeyDelegate }>({
  name: 'slashKeyHandler',

  addOptions() {
    return {
      delegate: {
        onKeyDown: () => false,
      },
    };
  },

  addProseMirrorPlugins() {
    const delegate = this.options.delegate;
    return [
      new Plugin({
        key: new PluginKey('notecraft-slash-key'),
        props: {
          handleKeyDown: (_view, event) => delegate.onKeyDown(event),
        },
      }),
    ];
  },
});

interface SlashMenuProps {
  items: SlashCommandItem[];
  selectedIndex: number;
  position: { top: number; left: number };
  onSelect: (item: SlashCommandItem) => void;
  onHover: (idx: number) => void;
  onClose: () => void;
}

export function SlashMenu({
  items,
  selectedIndex,
  position,
  onSelect,
  onHover,
  onClose,
}: SlashMenuProps) {
  return (
    <div
      className="nc-slash-menu"
      style={{ top: `${position.top}px`, left: `${position.left}px` }}
      role="listbox"
      aria-label="Insert block"
      onMouseDown={(e) => e.preventDefault()}
    >
      <div className="nc-slash-head">
        <span className="nc-mono-meta">Insert Block</span>
        <button type="button" className="nc-block-chip" onClick={onClose}>
          Esc
        </button>
      </div>
      {items.length === 0 ? (
        <div className="nc-slash-empty">No matching block type</div>
      ) : (
        <div className="nc-slash-list">
          {items.map((item, idx) => (
            <button
              key={item.id}
              type="button"
              role="option"
              aria-selected={idx === selectedIndex}
              className={`nc-slash-item ${idx === selectedIndex ? 'nc-slash-item--active' : ''}`}
              onMouseEnter={() => onHover(idx)}
              onClick={() => onSelect(item)}
            >
              <span className="nc-slash-badge" aria-hidden="true">
                {item.badge}
              </span>
              <span className="nc-slash-text">
                <span className="nc-slash-label">{item.label}</span>
                <span className="nc-slash-desc">{item.description}</span>
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
