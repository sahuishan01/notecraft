export interface SerializedScene {
  elements: unknown[];
  appState: {
    viewBackgroundColor?: string;
    gridSize?: number | null;
  };
}

export function extractBoardSearchText(elements: readonly unknown[]): string {
  const texts: string[] = [];
  for (const el of elements) {
    if (el && typeof el === 'object') {
      const rec = el as { isDeleted?: boolean; text?: unknown };
      if (!rec.isDeleted && typeof rec.text === 'string' && rec.text.trim()) {
        texts.push(rec.text.trim());
      }
    }
  }
  return texts.join('\n');
}

export function serializeScene(
  elements: readonly unknown[],
  appState: { viewBackgroundColor?: string; gridSize?: number | null },
): SerializedScene {
  const activeElements = elements.filter((el) => {
    if (!el || typeof el !== 'object') return false;
    return !(el as { isDeleted?: boolean }).isDeleted;
  });

  return {
    elements: [...activeElements],
    appState: {
      viewBackgroundColor: appState.viewBackgroundColor ?? '#1d211f',
      gridSize: appState.gridSize ?? null,
    },
  };
}

export function parseInitialScene(content: Record<string, unknown>): SerializedScene {
  const elements = Array.isArray(content.elements) ? content.elements : [];
  const rawAppState =
    content.appState && typeof content.appState === 'object'
      ? (content.appState as Record<string, unknown>)
      : {};
  return {
    elements,
    appState: {
      viewBackgroundColor:
        typeof rawAppState.viewBackgroundColor === 'string'
          ? rawAppState.viewBackgroundColor
          : '#1d211f',
      gridSize:
        typeof rawAppState.gridSize === 'number' ? rawAppState.gridSize : null,
    },
  };
}
