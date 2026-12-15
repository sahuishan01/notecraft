import { lazy, Suspense } from 'react';
import type { ItemEditorProps } from '../../sdk';

const WhiteboardEditor = lazy(() =>
  import('./WhiteboardEditor').then((m) => ({ default: m.WhiteboardEditor })),
);

export function LazyWhiteboardEditor(props: ItemEditorProps) {
  return (
    <Suspense
      fallback={
        <div style={{ padding: '24px', color: 'var(--nc-text-muted)', fontSize: '14px' }}>
          Loading whiteboard studio...
        </div>
      }
    >
      <WhiteboardEditor {...props} />
    </Suspense>
  );
}
