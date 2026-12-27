export interface UploadedAttachment {
  id: string;
  owner_id: string;
  item_id: string | null;
  filename: string;
  mime_type: string;
  size_bytes: number;
  url: string;
  created_at: number;
}

export function isSafeMediaUrl(src: string): boolean {
  if (!src || typeof src !== 'string') return false;
  const trimmed = src.trim();
  if (trimmed.startsWith('/')) return true;
  if (/^https?:\/\//i.test(trimmed)) return true;
  if (/^blob:/i.test(trimmed)) return true;
  return false;
}

export function getActivePublicShareToken(): string | null {
  if (typeof window === 'undefined') return null;
  const match = /^\/share\/([a-fA-F0-9]+)(?:\/|$)/.exec(window.location.pathname);
  return match?.[1] ?? null;
}

export function resolveAttachmentUrl(src: string): string {
  if (!isSafeMediaUrl(src)) return '';
  const trimmed = src.trim();
  const shareToken = getActivePublicShareToken();
  if (shareToken && trimmed.startsWith('/api/v1/attachments/')) {
    const attId = trimmed.slice('/api/v1/attachments/'.length).split('?')[0];
    if (attId) {
      return `/api/v1/public/items/${shareToken}/attachments/${attId}`;
    }
  }
  return trimmed;
}

export async function uploadAttachmentFile(
  file: File | Blob,
  options?: { itemId?: string; filename?: string; mimeType?: string },
): Promise<UploadedAttachment> {
  const name =
    options?.filename ??
    (file instanceof File && file.name ? file.name : 'attachment.bin');
  const mime =
    options?.mimeType ||
    file.type ||
    inferMimeFromFilename(name) ||
    'application/octet-stream';

  const headers: Record<string, string> = {
    'Content-Type': mime,
    'X-File-Name': encodeURIComponent(name),
  };
  if (options?.itemId) {
    headers['X-Item-Id'] = options.itemId;
  }

  const tauriInvoke = (window as { __TAURI_INTERNALS__?: { invoke?: <T>(c: string) => Promise<T> } })
    .__TAURI_INTERNALS__?.invoke;
  const base = tauriInvoke ? ((await tauriInvoke<string>('get_local_api_url').catch(() => '')) || '') : '';
  const desktopToken = tauriInvoke ? localStorage.getItem('notecraft-desktop-session-token') : null;
  if (desktopToken) {
    headers['Authorization'] = `Bearer ${desktopToken}`;
  }
  const res = await fetch(`${base}/api/v1/attachments`, {
    method: 'POST',
    credentials: base ? 'include' : 'same-origin',
    headers,
    body: file,
  });

  if (!res.ok) {
    if (res.status === 401 && typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('notecraft:unauthorized'));
    }
    let msg = `Upload failed (HTTP ${res.status})`;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) msg = body.error;
    } catch {
      // keep HTTP error
    }
    throw new Error(msg);
  }

  return (await res.json()) as UploadedAttachment;
}

export function inferMimeFromFilename(filename: string): string {
  const lower = filename.toLowerCase();
  if (lower.endsWith('.png')) return 'image/png';
  if (lower.endsWith('.jpg') || lower.endsWith('.jpeg')) return 'image/jpeg';
  if (lower.endsWith('.gif')) return 'image/gif';
  if (lower.endsWith('.webp')) return 'image/webp';
  if (lower.endsWith('.pdf')) return 'application/pdf';
  if (lower.endsWith('.webm')) return 'audio/webm';
  if (lower.endsWith('.ogg')) return 'audio/ogg';
  if (lower.endsWith('.mp3')) return 'audio/mpeg';
  if (lower.endsWith('.m4a') || lower.endsWith('.mp4')) return 'audio/mp4';
  if (lower.endsWith('.wav')) return 'audio/wav';
  if (lower.endsWith('.txt') || lower.endsWith('.md')) return 'text/plain';
  return 'application/octet-stream';
}

export function formatFileSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00';
  const total = Math.floor(seconds);
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

export function fileExtBadge(filename: string, mimeType: string): string {
  const parts = filename.split('.');
  if (parts.length > 1) {
    const ext = parts[parts.length - 1]?.trim().toUpperCase();
    if (ext && ext.length <= 5) return ext;
  }
  if (mimeType === 'application/pdf') return 'PDF';
  if (mimeType.startsWith('image/')) return 'IMG';
  if (mimeType.startsWith('audio/')) return 'AUDIO';
  return 'FILE';
}
