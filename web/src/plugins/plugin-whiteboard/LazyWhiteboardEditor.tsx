import { lazy, Suspense } from 'react';
import type { ItemEditorProps } from '../../sdk';

const WhiteboardEditor = lazy(() =>
  import('./WhiteboardEditor').then((m) => ({ default: m.WhiteboardEditor })),
);

export function LazyWhiteboardEditor(props: ItemEditorProps) {
  return (
    <Suspense
      fallback={
        <div className="nc-loader-wrap" role="status" aria-live="polite">
          <div className="nc-spinner" />
          <span>Loading whiteboard studio...</span>
        </div>
      }
    >
      <WhiteboardEditor {...props} />
    </Suspense>
  );
}
