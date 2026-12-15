import { describe, it, expect } from 'vitest';
import { extractBoardSearchText, parseInitialScene, serializeScene } from './sceneHelpers';

describe('plugin-whiteboard sceneHelpers', () => {
  it('filters deleted elements and extracts text for search', () => {
    const elements = [
      { id: '1', type: 'text', text: 'System Diagram', isDeleted: false },
      { id: '2', type: 'text', text: 'Deleted Text', isDeleted: true },
      { id: '3', type: 'rectangle', isDeleted: false },
    ];
    const scene = serializeScene(elements, { viewBackgroundColor: '#111111' });
    expect(scene.elements).toHaveLength(2);
    expect(extractBoardSearchText(scene.elements)).toBe('System Diagram');
  });

  it('parses empty content into safe defaults', () => {
    const parsed = parseInitialScene({});
    expect(parsed.elements).toEqual([]);
    expect(parsed.appState.viewBackgroundColor).toBe('#0f1115');
  });
});
