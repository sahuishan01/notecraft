export interface SwipeStart {
  x: number;
  y: number;
  time: number;
  edge: 'left' | 'right' | null;
  midBlocked: boolean;
}

const EDGE_ZONE_PX = 48;
const MIN_DISTANCE_PX = 56;
const MAX_DURATION_MS = 700;

export function isMidSwipeBlockedTarget(target: EventTarget | null): boolean {
  let node = target instanceof HTMLElement ? target : null;
  while (node) {
    if (
      node.classList.contains('excalidraw') ||
      node.classList.contains('nc-kanban-board') ||
      node.classList.contains('nc-db-table-wrap') ||
      node.classList.contains('nc-editor-toolbar') ||
      node.tagName === 'CANVAS' ||
      node.tagName === 'PRE' ||
      node.tagName === 'SELECT' ||
      (node.tagName === 'INPUT' && (node as HTMLInputElement).type === 'range')
    ) {
      return true;
    }
    if (
      node.scrollWidth > node.clientWidth + 6 &&
      getComputedStyle(node).overflowX !== 'hidden'
    ) {
      return true;
    }
    node = node.parentElement;
  }
  return false;
}

export function createSwipeStart(
  clientX: number,
  clientY: number,
  viewportWidth: number,
  target: EventTarget | null,
  now = Date.now(),
): SwipeStart {
  const edge =
    clientX <= EDGE_ZONE_PX
      ? 'left'
      : viewportWidth - clientX <= EDGE_ZONE_PX
        ? 'right'
        : null;
  return {
    x: clientX,
    y: clientY,
    time: now,
    edge,
    midBlocked: isMidSwipeBlockedTarget(target),
  };
}

export function resolveSwipeDirection(
  start: SwipeStart,
  endX: number,
  endY: number,
  now = Date.now(),
): 'left' | 'right' | null {
  if (now - start.time > MAX_DURATION_MS) return null;
  const dx = endX - start.x;
  const dy = endY - start.y;
  if (Math.abs(dx) < MIN_DISTANCE_PX) return null;
  if (Math.abs(dx) <= Math.abs(dy) * 1.5) return null;

  if (dx > 0) {
    if (start.midBlocked && start.edge !== 'left') return null;
    return 'right';
  }
  if (start.midBlocked && start.edge !== 'right') return null;
  return 'left';
}
