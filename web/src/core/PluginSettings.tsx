import { useState } from 'react';
import type { PluginHost } from './pluginHost';

interface PluginSettingsProps {
  host: PluginHost;
  onClose: () => void;
}

export function PluginSettings({ host, onClose }: PluginSettingsProps) {
  const [busyId, setBusyId] = useState<string | null>(null);
  const plugins = host.getPluginList();

  return (
    <div
      style={{
        position: 'fixed',
        inset: 0,
        background: 'rgba(0,0,0,0.6)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'center',
        zIndex: 1000,
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: 'min(640px, 92vw)',
          maxHeight: '80vh',
          overflowY: 'auto',
          background: 'var(--nc-surface)',
          border: '1px solid var(--nc-border)',
          borderRadius: '10px',
          padding: '18px',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            marginBottom: '14px',
          }}
        >
          <div>
            <div className="nc-mono-label">Plugin Registry</div>
            <h2 style={{ margin: '4px 0 0 0', fontSize: '18px' }}>Installed Plugins</h2>
          </div>
          <button className="nc-btn" onClick={onClose}>
            Close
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
                padding: '12px',
                background: 'var(--nc-bg)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
              }}
            >
              <div>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                  <strong>{manifest.name}</strong>
                  <span className="nc-mono-label">v{manifest.version}</span>
                  <span className="nc-mono-label">{manifest.id}</span>
                </div>
                <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px', marginTop: '4px' }}>
                  {manifest.description}
                </div>
              </div>
              <button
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
