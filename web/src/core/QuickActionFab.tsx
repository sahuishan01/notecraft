import { useEffect, useRef } from 'react';
import type {
  CommandRegistration,
  Item,
  ItemTypeRegistration,
  PluginHostAPI,
} from '../sdk';
import { Icon } from './icons';

interface QuickActionFabProps {
  itemTypes: ItemTypeRegistration[];
  commands: CommandRegistration[];
  activeItem: Item | null;
  targetWorkspaceTitle?: string | null;
  host: PluginHostAPI;
  hasRightPanels: boolean;
  open: boolean;
  onToggle: () => void;
  onClose: () => void;
  onCreateItem: (type: string) => void | Promise<void>;
  onOpenSearch: () => void;
  onToggleRightDrawer: () => void;
}

export function QuickActionFab({
  itemTypes,
  commands,
  activeItem,
  targetWorkspaceTitle,
  host,
  hasRightPanels,
  open,
  onToggle,
  onClose,
  onCreateItem,
  onOpenSearch,
  onToggleRightDrawer,
}: QuickActionFabProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, [open, onClose]);

  const dailyCmd = commands.find((c) => c.id === 'daily-notes.today');
  const importCmd = commands.find((c) => c.id === 'export.import-markdown');
  const exportCmd = commands.find((c) => c.id === 'export.workspace-zip');
  const isBoard = activeItem?.type === 'board';

  const runCommand = async (cmd: CommandRegistration) => {
    onClose();
    await cmd.run({ activeItem, host });
  };

  return (
    <div
      ref={wrapRef}
      className={`nc-fab-wrap ${isBoard ? 'nc-fab-wrap--board' : ''}`}
    >
      {open && (
        <div className="nc-fab-menu" role="menu" aria-label="Create and quick actions">
          {itemTypes.length > 0 && (
            <div className="nc-fab-group">
              <div className="nc-fab-group-label">
                {targetWorkspaceTitle ? `Create in ${targetWorkspaceTitle}` : 'Create new'}
              </div>
              {itemTypes.map((t) => (
                <button
                  key={t.type}
                  type="button"
                  role="menuitem"
                  className="nc-fab-item"
                  onClick={() => {
                    onClose();
                    void onCreateItem(t.type);
                  }}
                >
                  <Icon name={t.icon} size={15} />
                  <span>New {t.label}</span>
                </button>
              ))}
              <button
                type="button"
                role="menuitem"
                className="nc-fab-item"
                onClick={() => {
                  onClose();
                  void onCreateItem('folder');
                }}
              >
                <Icon name="folder" size={15} />
                <span>New Folder</span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="nc-fab-item"
                onClick={() => {
                  onClose();
                  void onCreateItem('workspace');
                }}
              >
                <Icon name="workspace" size={15} />
                <span>New Workspace</span>
              </button>
            </div>
          )}

          <div className="nc-fab-group">
            <div className="nc-fab-group-label">Quick actions</div>

            {dailyCmd && (
              <button
                type="button"
                role="menuitem"
                className="nc-fab-item"
                onClick={() => void runCommand(dailyCmd)}
              >
                <Icon name="daily" size={15} />
                <span>Today&apos;s Daily Note</span>
              </button>
            )}

            {importCmd && (
              <button
                type="button"
                role="menuitem"
                className="nc-fab-item"
                onClick={() => void runCommand(importCmd)}
              >
                <Icon name="upload" size={15} />
                <span>Import Markdown (.md)</span>
              </button>
            )}

            {exportCmd && (
              <button
                type="button"
                role="menuitem"
                className="nc-fab-item"
                onClick={() => void runCommand(exportCmd)}
              >
                <Icon name="download" size={15} />
                <span>Export Workspace (.zip)</span>
              </button>
            )}

            <button
              type="button"
              role="menuitem"
              className="nc-fab-item"
              onClick={() => {
                onClose();
                onOpenSearch();
              }}
            >
              <Icon name="search" size={15} />
              <span>Search &amp; Commands</span>
              <span className="nc-fab-shortcut">Ctrl+K</span>
            </button>

            {hasRightPanels && (
              <button
                type="button"
                role="menuitem"
                className="nc-fab-item"
                onClick={() => {
                  onClose();
                  onToggleRightDrawer();
                }}
              >
                <Icon name="panelRight" size={15} />
                <span>Outline &amp; Backlinks</span>
              </button>
            )}
          </div>
        </div>
      )}

      <button
        type="button"
        className={`nc-fab-btn ${open ? 'nc-fab-btn--open' : ''}`}
        aria-label="Quick create and actions"
        aria-expanded={open}
        aria-haspopup="menu"
        title="Quick create & actions"
        onClick={onToggle}
      >
        <Icon name="plus" size={19} className="nc-fab-icon" />
      </button>
    </div>
  );
}
