import { useState } from 'react';
import { Icon } from './icons';
import type { PluginHost } from './pluginHost';

interface PluginSettingsProps {
  host: PluginHost;
  onClose: () => void;
}

export function PluginSettings({ host, onClose }: PluginSettingsProps) {
  const [busyId, setBusyId] = useState<string | null>(null);
  const plugins = host.getPluginList();

  return (
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className="nc-modal"
        role="dialog"
        aria-modal="true"
        aria-label="Plugin manager"
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div>
            <h2 style={{ margin: 0, fontSize: '18px', fontWeight: 700 }}>Installed plugins</h2>
            <div style={{ fontSize: '13px', color: 'var(--nc-text-muted)', marginTop: '2px' }}>
              Enable or disable workspace capabilities independently.
            </div>
          </div>
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close plugin manager"
            onClick={onClose}
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
          {plugins.map(({ manifest, enabled }) => (
            <div
              key={manifest.id}
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                gap: '12px',
                padding: '12px 14px',
                background: 'var(--nc-bg)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
              }}
            >
              <div style={{ minWidth: 0 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
                  <strong>{manifest.name}</strong>
                  <span className="nc-mono-meta">v{manifest.version}</span>
                </div>
                <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px', marginTop: '4px' }}>
                  {manifest.description}
                </div>
              </div>
              <button
                type="button"
                className={`nc-btn ${enabled ? 'nc-btn-primary' : ''}`}
                disabled={busyId === manifest.id}
                onClick={async () => {
                  setBusyId(manifest.id);
                  try {
                    await host.togglePlugin(manifest.id, !enabled);
                  } finally {
                    setBusyId(null);
                  }
                }}
              >
                {enabled ? 'Enabled' : 'Disabled'}
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
