import type { Item, ItemTypeRegistration } from '../sdk';
import { getItemTags } from './hierarchy';
import { Icon } from './icons';

interface FolderViewProps {
  container: Item;
  ancestors: Item[];
  childrenItems: Item[];
  itemTypes: ItemTypeRegistration[];
  readOnly: boolean;
  getIcon: (type: string) => string;
  onOpenItem: (id: string) => void;
  onCreateChild: (type: string, parentId: string) => void;
  onOrganize: (item: Item) => void;
}

export function FolderView({
  container,
  ancestors,
  childrenItems,
  itemTypes,
  readOnly,
  getIcon,
  onOpenItem,
  onCreateChild,
  onOrganize,
}: FolderViewProps) {
  const tags = getItemTags(container);
  const folders = childrenItems.filter((c) => c.type === 'folder');
  const docs = childrenItems.filter((c) => c.type !== 'folder' && c.type !== 'record');

  return (
    <div className="nc-note-container">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px', flexWrap: 'wrap', marginBottom: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
          <span className="nc-pill">{container.type === 'workspace' ? 'Workspace' : 'Folder'}</span>
          {ancestors.map((a) => (
            <button
              key={a.id}
              type="button"
              className="nc-btn nc-btn-ghost"
              style={{ padding: '2px 6px', fontSize: '12px' }}
              onClick={() => onOpenItem(a.id)}
            >
              {a.title || 'Untitled'} /
            </button>
          ))}
        </div>

        {!readOnly && (
          <button type="button" className="nc-btn" onClick={() => onOrganize(container)}>
            <Icon name="organize" size={14} />
            <span>Rename &amp; Tag</span>
          </button>
        )}
      </div>

      <h1 style={{ margin: '0 0 8px 0', fontSize: 'clamp(22px, 3vw, 28px)', letterSpacing: '-0.02em' }}>
        {container.title || 'Untitled'}
      </h1>

      {tags.length > 0 && (
        <div className="nc-tag-list" style={{ marginBottom: '14px' }}>
          {tags.map((tag) => (
            <span key={tag} className="nc-tag-pill">
              #{tag}
            </span>
          ))}
        </div>
      )}

      {!readOnly && (
        <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', marginBottom: '20px' }}>
          <button
            type="button"
            className="nc-btn nc-btn-primary"
            onClick={() => onCreateChild('folder', container.id)}
          >
            <Icon name="folder" size={14} />
            <span>New Subfolder</span>
          </button>
          {itemTypes.map((t) => (
            <button
              key={t.type}
              type="button"
              className="nc-btn"
              onClick={() => onCreateChild(t.type, container.id)}
            >
              <Icon name={t.icon} size={14} />
              <span>New {t.label}</span>
            </button>
          ))}
        </div>
      )}

      {folders.length === 0 && docs.length === 0 ? (
        <div className="nc-rich-card" style={{ color: 'var(--nc-text-muted)', padding: '20px' }}>
          Empty {container.type}. Use the buttons above or drag items here in the sidebar.
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
          {folders.length > 0 && (
            <section>
              <div className="nc-section-label" style={{ marginBottom: '8px' }}>
                Folders ({folders.length})
              </div>
              <div className="nc-folder-grid">
                {folders.map((f) => (
                  <button
                    key={f.id}
                    type="button"
                    className="nc-folder-card"
                    onClick={() => onOpenItem(f.id)}
                  >
                    <Icon name="folder" size={17} />
                    <span className="nc-folder-card-title">{f.title || 'Untitled Folder'}</span>
                  </button>
                ))}
              </div>
            </section>
          )}

          {docs.length > 0 && (
            <section>
              <div className="nc-section-label" style={{ marginBottom: '8px' }}>
                Documents ({docs.length})
              </div>
              <div className="nc-folder-grid">
                {docs.map((d) => (
                  <button
                    key={d.id}
                    type="button"
                    className="nc-folder-card"
                    onClick={() => onOpenItem(d.id)}
                  >
                    <Icon name={getIcon(d.type)} size={16} />
                    <span className="nc-folder-card-title">{d.title || 'Untitled'}</span>
                    {getItemTags(d).slice(0, 2).map((t) => (
                      <span key={t} className="nc-pill">
                        #{t}
                      </span>
                    ))}
                  </button>
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
