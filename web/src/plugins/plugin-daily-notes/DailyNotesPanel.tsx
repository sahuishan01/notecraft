import { useState } from 'react';
import type { Item, PanelProps, PluginHostAPI } from '../../sdk';

export function todayISO(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, '0');
  const d = String(now.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export function isDailyNoteItem(item: Item): boolean {
  if (item.type !== 'note') return false;
  if (item.properties?.is_daily === true || typeof item.properties?.daily_date === 'string') {
    return true;
  }
  return /^\d{4}-\d{2}-\d{2}$/.test(item.title.trim());
}

export function extractDailyDateStr(item: Item): string {
  if (typeof item.properties?.daily_date === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(item.properties.daily_date)) {
    return item.properties.daily_date;
  }
  if (/^\d{4}-\d{2}-\d{2}$/.test(item.title.trim())) {
    return item.title.trim();
  }
  const d = new Date(item.created_at || Date.now());
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

function mergeDailyTag(properties: Record<string, unknown>): Record<string, unknown> {
  const existing = Array.isArray(properties.tags)
    ? properties.tags.map((t) => String(t).trim().toLowerCase()).filter(Boolean)
    : [];
  const nextTags = existing.includes('daily') ? existing : [...existing, 'daily'];
  return { ...properties, is_daily: true, tags: nextTags };
}

export async function ensureDailyMonthFolder(
  host: PluginHostAPI,
  dateStr: string,
  cachedFolders?: Item[],
): Promise<{ root: Item; month: Item }> {
  const folders = cachedFolders ?? (await host.items.list({ type: 'folder' }));
  let root = folders.find(
    (f) =>
      f.properties?.system_folder === 'daily-root' ||
      (f.title.trim() === 'Daily Notes' && f.parent_id === null),
  );
  if (!root) {
    root = await host.items.create({
      type: 'folder',
      title: 'Daily Notes',
      parent_id: null,
      properties: { system_folder: 'daily-root', tags: ['daily'] },
      search_text: 'Daily Notes',
    });
    folders.push(root);
  }

  const monthKey = /^\d{4}-\d{2}/.test(dateStr) ? dateStr.slice(0, 7) : 'Archive';
  let month = folders.find(
    (f) =>
      f.parent_id === root!.id &&
      (f.properties?.daily_month === monthKey || f.title.trim() === monthKey),
  );
  if (!month) {
    month = await host.items.create({
      type: 'folder',
      title: monthKey,
      parent_id: root.id,
      properties: { system_folder: 'daily-month', daily_month: monthKey, tags: ['daily'] },
      search_text: `Daily Notes ${monthKey}`,
    });
    folders.push(month);
  }

  return { root, month };
}

export async function openOrCreateDailyNote(host: PluginHostAPI, dateStr: string): Promise<void> {
  const notes = await host.items.list({ type: 'note' });
  const existing = notes.find(
    (item) => item.title.trim() === dateStr || item.properties.daily_date === dateStr,
  );
  if (existing) {
    if (existing.parent_id === null) {
      const { month } = await ensureDailyMonthFolder(host, dateStr);
      await host.items.update(existing.id, {
        parent_id: month.id,
        properties: mergeDailyTag({ ...existing.properties, daily_date: dateStr }),
      });
    }
    host.ui.openItem(existing.id);
    return;
  }

  const { month } = await ensureDailyMonthFolder(host, dateStr);
  const created = await host.items.create({
    type: 'note',
    title: dateStr,
    parent_id: month.id,
    properties: { is_daily: true, daily_date: dateStr, tags: ['daily'] },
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
    search_text: `Daily Note ${dateStr} #daily Focus Tasks Log`,
  });
  host.ui.openItem(created.id);
}

export async function organizeExistingDailyNotes(host: PluginHostAPI): Promise<number> {
  const [notes, folders] = await Promise.all([
    host.items.list({ type: 'note' }),
    host.items.list({ type: 'folder' }),
  ]);
  const ungrouped = notes.filter((n) => isDailyNoteItem(n) && n.parent_id === null);
  let moved = 0;

  for (const note of ungrouped) {
    const dateStr = extractDailyDateStr(note);
    const { month } = await ensureDailyMonthFolder(host, dateStr, folders);
    await host.items.update(note.id, {
      parent_id: month.id,
      properties: mergeDailyTag({ ...note.properties, daily_date: dateStr }),
    });
    moved += 1;
  }

  return moved;
}

export function DailyNotesPanel({ host }: PanelProps) {
  const [selectedDate, setSelectedDate] = useState(() => todayISO());
  const [grouping, setGrouping] = useState(false);

  const handleGroupExisting = async () => {
    setGrouping(true);
    try {
      const moved = await organizeExistingDailyNotes(host);
      host.ui.notify(
        moved > 0
          ? `Grouped ${moved} daily note(s) into Daily Notes folders`
          : 'All daily notes are already grouped',
        'success',
      );
    } catch (err) {
      host.ui.notify(err instanceof Error ? err.message : 'Failed to group daily notes', 'error');
    } finally {
      setGrouping(false);
    }
  };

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
      <button
        type="button"
        className="nc-btn nc-btn-ghost"
        style={{ width: '100%', fontSize: '11.5px', padding: '5px 8px' }}
        disabled={grouping}
        onClick={() => void handleGroupExisting()}
      >
        {grouping ? 'Grouping...' : 'Group Existing Daily Notes'}
      </button>
    </div>
  );
}
