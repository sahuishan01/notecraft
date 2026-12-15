import type { RefObject, TouchEvent as ReactTouchEvent } from 'react';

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
const LOCK_SLOP_PX = 8;
const SNAP_OPEN_THRESHOLD = 0.28;
const SNAP_KEEP_OPEN_THRESHOLD = 0.72;
const FLICK_VELOCITY_PX_MS = 0.32;
const MIN_FLICK_DISTANCE_PX = 28;

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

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

export interface DragTargetChoice {
  drawer: 'left' | 'right';
  startOpen: boolean;
}

export function decideSwipeDrawer(
  start: SwipeStart,
  dx: number,
  leftOpen: boolean,
  rightOpen: boolean,
  allowLeft = true,
  allowRight = true,
): DragTargetChoice | null {
  if (dx === 0) return null;

  if (leftOpen) {
    if (allowLeft && dx < 0) return { drawer: 'left', startOpen: true };
    return null;
  }

  if (rightOpen) {
    if (allowRight && dx > 0) return { drawer: 'right', startOpen: true };
    return null;
  }

  if (dx > 0) {
    if (!allowLeft) return null;
    if (start.midBlocked && start.edge !== 'left') return null;
    return { drawer: 'left', startOpen: false };
  }

  if (!allowRight) return null;
  if (start.midBlocked && start.edge !== 'right') return null;
  return { drawer: 'right', startOpen: false };
}

export function computeDrawerDragState(
  drawer: 'left' | 'right',
  startOpen: boolean,
  deltaFromAnchor: number,
  drawerWidth: number,
): { progress: number; offsetPx: number } {
  const safeWidth = Math.max(160, drawerWidth);
  const progress =
    drawer === 'left'
      ? startOpen
        ? clamp(1 + deltaFromAnchor / safeWidth, 0, 1)
        : clamp(deltaFromAnchor / safeWidth, 0, 1)
      : startOpen
        ? clamp(1 - deltaFromAnchor / safeWidth, 0, 1)
        : clamp(-deltaFromAnchor / safeWidth, 0, 1);

  const offsetPx =
    drawer === 'left'
      ? -(1 - progress) * safeWidth
      : (1 - progress) * safeWidth;

  return { progress, offsetPx };
}

export function resolveDrawerCommit(
  drawer: 'left' | 'right',
  startOpen: boolean,
  progress: number,
  velocityPxPerMs: number,
  totalDragPx: number,
): boolean {
  if (Math.abs(totalDragPx) >= MIN_FLICK_DISTANCE_PX) {
    const flickOpen =
      drawer === 'left'
        ? velocityPxPerMs > FLICK_VELOCITY_PX_MS
        : velocityPxPerMs < -FLICK_VELOCITY_PX_MS;
    const flickClose =
      drawer === 'left'
        ? velocityPxPerMs < -FLICK_VELOCITY_PX_MS
        : velocityPxPerMs > FLICK_VELOCITY_PX_MS;

    if (!startOpen && flickOpen) return true;
    if (startOpen && flickClose) return false;
  }

  return startOpen
    ? progress >= SNAP_KEEP_OPEN_THRESHOLD
    : progress >= SNAP_OPEN_THRESHOLD;
}

interface ActiveDragSession {
  start: SwipeStart;
  axis: 'pending' | 'horizontal' | 'vertical';
  choice: DragTargetChoice | null;
  anchorX: number;
  drawerWidth: number;
  lastX: number;
  lastTime: number;
  velocityX: number;
  lastProgress: number;
  lastDelta: number;
  didMove: boolean;
}

export interface DrawerTouchConfig {
  disabled: boolean;
  isMobile: boolean;
  leftOpen: boolean;
  rightOpen: boolean;
  allowLeft?: boolean;
  allowRight?: boolean;
  leftRef?: RefObject<HTMLElement | null>;
  rightRef?: RefObject<HTMLElement | null>;
  backdropRef?: RefObject<HTMLElement | null>;
  onLeftChange?: (open: boolean) => void;
  onRightChange?: (open: boolean) => void;
  onDesktopSwipe?: (dir: 'left' | 'right') => void;
}

export class DrawerDragTracker {
  private session: ActiveDragSession | null = null;

  private getDrawerEl(
    drawer: 'left' | 'right',
    cfg: Pick<DrawerTouchConfig, 'leftRef' | 'rightRef'>,
  ): HTMLElement | null {
    return drawer === 'left' ? (cfg.leftRef?.current ?? null) : (cfg.rightRef?.current ?? null);
  }

  private clearStyles(cfg: Pick<DrawerTouchConfig, 'leftRef' | 'rightRef' | 'backdropRef'>) {
    const targets = [cfg.leftRef?.current, cfg.rightRef?.current, cfg.backdropRef?.current];
    for (const el of targets) {
      if (!el) continue;
      if (el.classList.contains('nc-drawer--dragging')) {
        el.classList.remove('nc-drawer--dragging');
        void el.offsetWidth;
      }
      el.style.transform = '';
      el.style.opacity = '';
      el.style.pointerEvents = '';
    }
  }

  handleTouchStart(e: ReactTouchEvent<HTMLElement>, cfg: DrawerTouchConfig) {
    if (cfg.disabled || e.touches.length !== 1) {
      this.session = null;
      return;
    }
    const touch = e.touches[0];
    if (!touch) return;
    const now = Date.now();
    const start = createSwipeStart(
      touch.clientX,
      touch.clientY,
      window.innerWidth,
      e.target,
      now,
    );
    const fallbackWidth = Math.min(Math.round(window.innerWidth * 0.85), 310);
    this.session = {
      start,
      axis: 'pending',
      choice: null,
      anchorX: touch.clientX,
      drawerWidth: fallbackWidth,
      lastX: touch.clientX,
      lastTime: now,
      velocityX: 0,
      lastProgress: 0,
      lastDelta: 0,
      didMove: false,
    };
  }

  handleTouchMove(e: ReactTouchEvent<HTMLElement>, cfg: DrawerTouchConfig) {
    const s = this.session;
    if (!s || !cfg.isMobile || s.axis === 'vertical' || e.touches.length !== 1) return;
    const touch = e.touches[0];
    if (!touch) return;

    const now = Date.now();
    const dx = touch.clientX - s.start.x;
    const dy = touch.clientY - s.start.y;

    if (s.axis === 'pending') {
      if (Math.abs(dx) < LOCK_SLOP_PX && Math.abs(dy) < LOCK_SLOP_PX) return;
      if (Math.abs(dy) > Math.abs(dx) * 1.15) {
        s.axis = 'vertical';
        return;
      }

      const choice = decideSwipeDrawer(
        s.start,
        dx,
        cfg.leftOpen,
        cfg.rightOpen,
        cfg.allowLeft ?? true,
        cfg.allowRight ?? true,
      );
      if (!choice) {
        s.axis = 'vertical';
        return;
      }

      const targetEl = this.getDrawerEl(choice.drawer, cfg);
      const measured = targetEl?.offsetWidth ?? 0;
      s.drawerWidth = measured > 0 ? measured : Math.min(Math.round(window.innerWidth * 0.85), 310);
      s.choice = choice;
      s.axis = 'horizontal';
      s.anchorX = touch.clientX;
      s.lastProgress = choice.startOpen ? 1 : 0;

      const backdrop = cfg.backdropRef?.current ?? null;
      if (targetEl) {
        targetEl.classList.add('nc-drawer--dragging');
      }
      if (backdrop) {
        backdrop.classList.add('nc-drawer--dragging');
      }
    }

    if (s.axis !== 'horizontal' || !s.choice) return;
    s.didMove = true;

    const dt = now - s.lastTime;
    if (dt >= 4) {
      const instantVel = (touch.clientX - s.lastX) / dt;
      s.velocityX = s.velocityX * 0.4 + instantVel * 0.6;
      s.lastX = touch.clientX;
      s.lastTime = now;
    }

    const deltaFromAnchor = touch.clientX - s.anchorX;
    s.lastDelta = deltaFromAnchor;
    const { progress, offsetPx } = computeDrawerDragState(
      s.choice.drawer,
      s.choice.startOpen,
      deltaFromAnchor,
      s.drawerWidth,
    );
    s.lastProgress = progress;

    const targetEl = this.getDrawerEl(s.choice.drawer, cfg);
    const backdrop = cfg.backdropRef?.current ?? null;
    if (targetEl) {
      targetEl.style.transform = `translateX(${offsetPx.toFixed(1)}px)`;
    }
    if (backdrop) {
      backdrop.style.opacity = progress.toFixed(3);
      backdrop.style.pointerEvents = progress > 0.05 ? 'auto' : 'none';
    }
  }

  handleTouchEnd(e: ReactTouchEvent<HTMLElement>, cfg: DrawerTouchConfig) {
    const s = this.session;
    this.session = null;
    if (!s) {
      this.clearStyles(cfg);
      return;
    }

    if (s.axis === 'horizontal' && s.didMove && s.choice) {
      const shouldOpen = resolveDrawerCommit(
        s.choice.drawer,
        s.choice.startOpen,
        s.lastProgress,
        s.velocityX,
        s.lastDelta,
      );
      this.clearStyles(cfg);
      if (s.choice.drawer === 'left') {
        cfg.onLeftChange?.(shouldOpen);
      } else {
        cfg.onRightChange?.(shouldOpen);
      }
      return;
    }

    this.clearStyles(cfg);
    if (s.axis === 'vertical' || e.changedTouches.length === 0) return;
    const touch = e.changedTouches[0];
    if (!touch) return;

    const dir = resolveSwipeDirection(s.start, touch.clientX, touch.clientY);
    if (!dir) return;

    if (!cfg.isMobile) {
      cfg.onDesktopSwipe?.(dir);
      return;
    }

    if (dir === 'right') {
      if (cfg.rightOpen) {
        cfg.onRightChange?.(false);
      } else if (cfg.allowLeft ?? true) {
        cfg.onLeftChange?.(true);
      }
    } else if (cfg.leftOpen) {
      cfg.onLeftChange?.(false);
    } else if (cfg.allowRight ?? true) {
      cfg.onRightChange?.(true);
    }
  }

  handleTouchCancel(cfg: Pick<DrawerTouchConfig, 'leftRef' | 'rightRef' | 'backdropRef'>) {
    this.session = null;
    this.clearStyles(cfg);
  }
}
