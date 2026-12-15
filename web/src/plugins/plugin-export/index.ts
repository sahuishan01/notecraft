import JSZip from 'jszip';
import type { PluginDefinition, PluginHostAPI } from '../../sdk';
import { markdownToTiptapJson, noteItemToMarkdownFile, sanitizeFilename } from './exportHelpers';
import { manifest } from './manifest';

async function exportWorkspaceZip(host: PluginHostAPI): Promise<void> {
  const items = await host.items.list();
  const zip = new JSZip();

  for (const item of items) {
    const slug = `${sanitizeFilename(item.title)}-${item.id.slice(0, 6)}`;
    if (item.type === 'note') {
      zip.file(`notes/${slug}.md`, noteItemToMarkdownFile(item));
    } else if (item.type === 'board') {
      zip.file(
        `boards/${slug}.excalidraw`,
        JSON.stringify(
          {
            type: 'excalidraw',
            version: 2,
            source: 'notecraft',
            ...item.content,
          },
          null,
          2,
        ),
      );
    } else if (item.type === 'database') {
      const children = items.filter((r) => r.type === 'record' && r.parent_id === item.id);
      zip.file(
        `databases/${slug}.json`,
        JSON.stringify({ database: item, records: children }, null, 2),
      );
    } else if (item.type !== 'record') {
      zip.file(`other/${slug}.json`, JSON.stringify(item, null, 2));
    }
  }

  const blob = await zip.generateAsync({ type: 'blob' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `notecraft-export-${new Date().toISOString().slice(0, 10)}.zip`;
  a.click();
  URL.revokeObjectURL(url);
  host.ui.notify(`Exported ${items.length} items to ZIP`, 'success');
}

function importMarkdownFiles(host: PluginHostAPI): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '.md,.markdown,text/markdown';
  input.multiple = true;
  input.onchange = async () => {
    const files = Array.from(input.files ?? []);
    if (files.length === 0) return;

    let lastId: string | null = null;
    for (const file of files) {
      const text = await file.text();
      const parsed = markdownToTiptapJson(text);
      const fallbackTitle = file.name.replace(/\.(md|markdown)$/i, '');
      const created = await host.items.create({
        type: 'note',
        title: parsed.title !== 'Imported Note' ? parsed.title : fallbackTitle,
        content: parsed.content,
        search_text: parsed.searchText,
      });
      lastId = created.id;
    }

    if (lastId) host.ui.openItem(lastId);
    host.ui.notify(`Imported ${files.length} Markdown file(s)`, 'success');
  };
  input.click();
}

export const pluginExport: PluginDefinition = {
  manifest,
  register(host) {
    host.registerCommand({
      id: 'export.workspace-zip',
      label: 'Export Workspace (ZIP)',
      group: 'Export / Import',
      run: async ({ host: h }) => {
        await exportWorkspaceZip(h);
      },
    });

    host.registerCommand({
      id: 'export.import-markdown',
      label: 'Import Markdown Files (.md)',
      group: 'Export / Import',
      run: ({ host: h }) => {
        importMarkdownFiles(h);
      },
    });
  },
};
