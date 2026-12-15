import { useState } from 'react';
import type { PanelProps, PluginHostAPI } from '../../sdk';

export function todayISO(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, '0');
  const d = String(now.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export async function openOrCreateDailyNote(host: PluginHostAPI, dateStr: string): Promise<void> {
  const existing = (await host.items.list({ type: 'note' })).find(
    (item) => item.title.trim() === dateStr || item.properties.daily_date === dateStr,
  );
  if (existing) {
    host.ui.openItem(existing.id);
    return;
  }

  const created = await host.items.create({
    type: 'note',
    title: dateStr,
    properties: { is_daily: true, daily_date: dateStr },
    content: {
      type: 'doc',
      content: [
        { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Focus' }] },
        { type: 'paragraph' },
        { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Tasks' }] },
        {
          type: 'taskList',
          content: [
            {
              type: 'taskItem',
              attrs: { checked: false },
              content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Plan today' }] }],
            },
          ],
        },
        { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Log' }] },
        { type: 'paragraph' },
      ],
    },
    search_text: `Daily Note ${dateStr} Focus Tasks Log`,
  });
  host.ui.openItem(created.id);
}

export function DailyNotesPanel({ host }: PanelProps) {
  const [selectedDate, setSelectedDate] = useState(() => todayISO());

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
      <button
        type="button"
        className="nc-btn nc-btn-primary"
        style={{ width: '100%' }}
        onClick={() => void openOrCreateDailyNote(host, todayISO())}
      >
        Today ({todayISO()})
      </button>
      <div style={{ display: 'flex', gap: '6px' }}>
        <input
          className="nc-input"
          type="date"
          aria-label="Jump to daily note date"
          style={{ flex: 1, fontSize: '12px' }}
          value={selectedDate}
          onChange={(e) => setSelectedDate(e.target.value)}
        />
        <button
          type="button"
          className="nc-btn"
          style={{ fontSize: '12px' }}
          onClick={() => {
            if (selectedDate) void openOrCreateDailyNote(host, selectedDate);
          }}
        >
          Go
        </button>
      </div>
    </div>
  );
}
