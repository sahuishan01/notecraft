import { Component, StrictMode, type ErrorInfo, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/tokens.css';
import './styles/layout.css';
import 'katex/dist/katex.min.css';
import { Shell } from './core/Shell';

interface ErrorBoundaryState {
  error: Error | null;
}

class AppErrorBoundary extends Component<{ children: ReactNode }, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('NoteCraft render failure:', error, info);
  }

  render() {
    if (this.state.error) {
      return (
        <div
          style={{
            minHeight: '100dvh',
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '24px',
            gap: '12px',
            background: 'var(--nc-bg)',
            color: 'var(--nc-text)',
            textAlign: 'center',
          }}
        >
          <h1 style={{ margin: 0, fontSize: '20px' }}>Unable to render NoteCraft</h1>
          <p style={{ margin: 0, color: 'var(--nc-danger)', maxWidth: '48ch', fontSize: '13.5px' }}>
            {this.state.error.message}
          </p>
          <button
            type="button"
            className="nc-btn nc-btn-primary"
            onClick={() => window.location.reload()}
          >
            Reload Workspace
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AppErrorBoundary>
      <Shell />
    </AppErrorBoundary>
  </StrictMode>,
);
