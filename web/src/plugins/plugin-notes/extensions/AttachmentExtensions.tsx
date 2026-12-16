import { useEffect, useRef, useState } from 'react';
import { mergeAttributes, Node } from '@tiptap/core';
import { NodeViewWrapper, ReactNodeViewRenderer, type ReactNodeViewProps } from '@tiptap/react';
import {
  fileExtBadge,
  formatDuration,
  formatFileSize,
  resolveAttachmentUrl,
  uploadAttachmentFile,
  type UploadedAttachment,
} from '../attachmentApi';

/* ── Image Attachment Block ─────────────────────────────────────────────── */

function ImageAttachmentView({ node, updateAttributes, deleteNode, editor }: ReactNodeViewProps) {
  const src = resolveAttachmentUrl(String(node.attrs.src ?? ''));
  const filename = String(node.attrs.filename ?? 'image');
  const alt = String(node.attrs.alt ?? '');
  const sizeBytes = Number(node.attrs.sizeBytes ?? 0);
  const widthPct = Number(node.attrs.widthPct ?? 100);
  const editable = editor.isEditable;
  const [lightboxOpen, setLightboxOpen] = useState(false);

  return (
    <NodeViewWrapper
      className="nc-rich-card nc-image-block"
      data-type="image-attachment"
      contentEditable={false}
    >
      <div className="nc-image-frame" style={{ maxWidth: `${widthPct}%` }}>
        {src ? (
          <img
            src={src}
            alt={alt || filename}
            className="nc-image-el"
            loading="lazy"
            onClick={() => setLightboxOpen(true)}
          />
        ) : (
          <div className="nc-mono-meta" style={{ padding: '16px' }}>
            Image source unavailable
          </div>
        )}
      </div>

      <div className="nc-image-meta">
        {editable ? (
          <input
            type="text"
            className="nc-image-caption-input"
            aria-label="Image caption"
            placeholder="Add a caption..."
            value={alt}
            onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => e.stopPropagation()}
            onChange={(e) => updateAttributes({ alt: e.target.value })}
          />
        ) : (
          alt && <span className="nc-mono-meta">{alt}</span>
        )}

        <div className="nc-image-actions">
          {sizeBytes > 0 && <span className="nc-mono-meta">{formatFileSize(sizeBytes)}</span>}
          {editable &&
            ([50, 75, 100] as const).map((pct) => (
              <button
                key={pct}
                type="button"
                className={`nc-block-chip ${widthPct === pct ? 'nc-block-chip--active' : ''}`}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => updateAttributes({ widthPct: pct })}
              >
                {pct}%
              </button>
            ))}
          {src && (
            <>
              <button
                type="button"
                className="nc-block-chip"
                onClick={() => setLightboxOpen(true)}
              >
                Zoom
              </button>
              <a className="nc-block-chip" href={src} download={filename}>
                Save
              </a>
            </>
          )}
          {editable && (
            <button
              type="button"
              className="nc-block-chip"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => deleteNode()}
            >
              Remove
            </button>
          )}
        </div>
      </div>

      {lightboxOpen && src && (
        <div
          className="nc-lightbox-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={alt || filename}
          onClick={() => setLightboxOpen(false)}
        >
          <div className="nc-lightbox-inner" onClick={(e) => e.stopPropagation()}>
            <img src={src} alt={alt || filename} className="nc-lightbox-img" />
            <div className="nc-lightbox-bar">
              <span className="nc-mono-meta">{alt || filename}</span>
              <button type="button" className="nc-btn" onClick={() => setLightboxOpen(false)}>
                Close
              </button>
            </div>
          </div>
        </div>
      )}
    </NodeViewWrapper>
  );
}

export const ImageAttachmentExtension = Node.create({
  name: 'imageAttachment',
  group: 'block',
  atom: true,

  addAttributes() {
    return {
      src: { default: '' },
      attachmentId: { default: '' },
      filename: { default: 'image.png' },
      mimeType: { default: 'image/png' },
      sizeBytes: { default: 0 },
      alt: { default: '' },
      widthPct: { default: 100 },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="image-attachment"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'image-attachment' })];
  },

  addNodeView() {
    return ReactNodeViewRenderer(ImageAttachmentView);
  },
});

/* ── PDF & File Attachment Block ────────────────────────────────────────── */

function FileAttachmentView({ node, deleteNode, editor }: ReactNodeViewProps) {
  const src = resolveAttachmentUrl(String(node.attrs.src ?? ''));
  const filename = String(node.attrs.filename ?? 'file');
  const mimeType = String(node.attrs.mimeType ?? 'application/octet-stream');
  const sizeBytes = Number(node.attrs.sizeBytes ?? 0);
  const editable = editor.isEditable;
  const isPdf = mimeType === 'application/pdf' || filename.toLowerCase().endsWith('.pdf');
  const [previewPdf, setPreviewPdf] = useState(isPdf);

  return (
    <NodeViewWrapper
      className="nc-rich-card nc-file-block"
      data-type="file-attachment"
      contentEditable={false}
    >
      <div className="nc-file-row">
        <span className="nc-file-badge">{fileExtBadge(filename, mimeType)}</span>
        <div className="nc-file-info">
          <div className="nc-file-name">{filename}</div>
          <div className="nc-mono-meta">
            {formatFileSize(sizeBytes)} {mimeType !== 'application/octet-stream' ? `• ${mimeType}` : ''}
          </div>
        </div>
        <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
          {isPdf && src && (
            <button
              type="button"
              className={`nc-block-chip ${previewPdf ? 'nc-block-chip--active' : ''}`}
              onClick={() => setPreviewPdf((v) => !v)}
            >
              {previewPdf ? 'Hide PDF' : 'Preview PDF'}
            </button>
          )}
          {src && (
            <a className="nc-block-chip" href={src} download={filename}>
              Download
            </a>
          )}
          {editable && (
            <button
              type="button"
              className="nc-block-chip"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => deleteNode()}
            >
              Remove
            </button>
          )}
        </div>
      </div>

      {isPdf && previewPdf && src && (
        <div className="nc-pdf-wrap">
          <iframe className="nc-pdf-frame" src={src} title={filename} />
          <div className="nc-pdf-hint">
            <span className="nc-mono-meta">If your device does not render inline PDFs:</span>
            <a className="nc-block-chip" href={src} target="_blank" rel="noopener noreferrer">
              Open PDF
            </a>
          </div>
        </div>
      )}
    </NodeViewWrapper>
  );
}

export const FileAttachmentExtension = Node.create({
  name: 'fileAttachment',
  group: 'block',
  atom: true,

  addAttributes() {
    return {
      src: { default: '' },
      attachmentId: { default: '' },
      filename: { default: 'document.pdf' },
      mimeType: { default: 'application/pdf' },
      sizeBytes: { default: 0 },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="file-attachment"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'file-attachment' })];
  },

  addNodeView() {
    return ReactNodeViewRenderer(FileAttachmentView);
  },
});

/* ── Audio Recorder & Player Block ──────────────────────────────────────── */

export interface AudioBlockOptions {
  onUpload?: (file: File | Blob, filename: string, mimeType: string) => Promise<UploadedAttachment>;
  onNotify?: (message: string, level?: 'info' | 'success' | 'error') => void;
}

function AudioBlockView({
  node,
  updateAttributes,
  deleteNode,
  editor,
  extension,
}: ReactNodeViewProps) {
  const src = resolveAttachmentUrl(String(node.attrs.src ?? ''));
  const filename = String(node.attrs.filename ?? 'voice-note.webm');
  const title = String(node.attrs.title ?? 'Voice Memo');
  const sizeBytes = Number(node.attrs.sizeBytes ?? 0);
  const durationSec = Number(node.attrs.durationSec ?? 0);
  const editable = editor.isEditable;
  const opts = extension.options as AudioBlockOptions;

  const [recording, setRecording] = useState(false);
  const [elapsedSec, setElapsedSec] = useState(0);
  const [uploading, setUploading] = useState(false);
  const [recError, setRecError] = useState<string | null>(null);

  const recorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const timerRef = useRef<number | null>(null);
  const chunksRef = useRef<BlobPart[]>([]);
  const startedAtRef = useRef<number>(0);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const stopTracks = () => {
    if (timerRef.current !== null) {
      window.clearInterval(timerRef.current);
      timerRef.current = null;
    }
    if (streamRef.current) {
      for (const track of streamRef.current.getTracks()) {
        track.stop();
      }
      streamRef.current = null;
    }
  };

  useEffect(() => {
    return () => {
      try {
        if (recorderRef.current && recorderRef.current.state !== 'inactive') {
          recorderRef.current.stop();
        }
      } catch {
        // ignore unmount recorder errors
      }
      stopTracks();
    };
  }, []);

  const uploadBlob = async (blob: Blob, targetName: string, mimeType: string, seconds: number) => {
    setUploading(true);
    setRecError(null);
    try {
      const uploaded = opts.onUpload
        ? await opts.onUpload(blob, targetName, mimeType)
        : await uploadAttachmentFile(blob, { filename: targetName, mimeType });
      updateAttributes({
        src: uploaded.url,
        attachmentId: uploaded.id,
        filename: uploaded.filename,
        mimeType: uploaded.mime_type,
        sizeBytes: uploaded.size_bytes,
        durationSec: Math.round(seconds),
      });
      opts.onNotify?.('Audio attached to note', 'success');
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to upload audio';
      setRecError(msg);
      opts.onNotify?.(msg, 'error');
    } finally {
      setUploading(false);
    }
  };

  const startRecording = async () => {
    setRecError(null);
    if (typeof navigator === 'undefined' || !navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
      setRecError('Microphone recording is unavailable in this environment. You can upload an audio file instead.');
      return;
    }

    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef.current = stream;

      const preferredTypes = ['audio/webm;codecs=opus', 'audio/webm', 'audio/ogg;codecs=opus', 'audio/mp4'];
      const mimeType = preferredTypes.find((t) => MediaRecorder.isTypeSupported(t)) ?? '';
      const recorder = mimeType ? new MediaRecorder(stream, { mimeType }) : new MediaRecorder(stream);
      recorderRef.current = recorder;
      chunksRef.current = [];
      startedAtRef.current = Date.now();
      setElapsedSec(0);

      recorder.ondataavailable = (ev) => {
        if (ev.data && ev.data.size > 0) {
          chunksRef.current.push(ev.data);
        }
      };

      recorder.onstop = () => {
        const finalMime = recorder.mimeType || mimeType || 'audio/webm';
        const ext = finalMime.includes('ogg') ? 'ogg' : finalMime.includes('mp4') ? 'm4a' : 'webm';
        const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
        const targetName = `voice-${stamp}.${ext}`;
        const elapsed = Math.max(1, (Date.now() - startedAtRef.current) / 1000);
        const blob = new Blob(chunksRef.current, { type: finalMime });
        stopTracks();
        setRecording(false);
        if (blob.size > 0) {
          void uploadBlob(blob, targetName, finalMime, elapsed);
        }
      };

      recorder.start(250);
      setRecording(true);
      timerRef.current = window.setInterval(() => {
        setElapsedSec(Math.floor((Date.now() - startedAtRef.current) / 1000));
      }, 400);
    } catch (err) {
      stopTracks();
      setRecording(false);
      setRecError(
        err instanceof Error
          ? `Microphone access failed: ${err.message}`
          : 'Microphone permission denied',
      );
    }
  };

  const stopRecording = () => {
    if (recorderRef.current && recorderRef.current.state !== 'inactive') {
      recorderRef.current.stop();
    } else {
      stopTracks();
      setRecording(false);
    }
  };

  return (
    <NodeViewWrapper
      className="nc-rich-card nc-audio-block"
      data-type="audio-block"
      contentEditable={false}
    >
      <div className="nc-rich-card-head">
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <span className="nc-file-badge">AUDIO</span>
          {editable ? (
            <input
              type="text"
              className="nc-audio-title-input"
              aria-label="Audio memo title"
              value={title}
              onClick={(e) => e.stopPropagation()}
              onKeyDown={(e) => e.stopPropagation()}
              onChange={(e) => updateAttributes({ title: e.target.value })}
            />
          ) : (
            <span className="nc-file-name">{title}</span>
          )}
        </div>

        <div style={{ display: 'flex', gap: '6px', alignItems: 'center', flexWrap: 'wrap' }}>
          {durationSec > 0 && <span className="nc-mono-meta">{formatDuration(durationSec)}</span>}
          {sizeBytes > 0 && <span className="nc-mono-meta">{formatFileSize(sizeBytes)}</span>}
          {src && (
            <a className="nc-block-chip" href={src} download={filename}>
              Download
            </a>
          )}
          {editable && (
            <button
              type="button"
              className="nc-block-chip"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => deleteNode()}
            >
              Remove
            </button>
          )}
        </div>
      </div>

      {src ? (
        <audio className="nc-audio-player" controls preload="metadata" src={src} />
      ) : editable ? (
        <div className="nc-audio-recorder">
          {recording ? (
            <div style={{ display: 'flex', alignItems: 'center', gap: '10px', flexWrap: 'wrap' }}>
              <span className="nc-rec-dot" aria-hidden="true" />
              <span className="nc-mono-meta">Recording {formatDuration(elapsedSec)}</span>
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                onClick={stopRecording}
              >
                Stop & Save
              </button>
            </div>
          ) : (
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                disabled={uploading}
                onClick={() => void startRecording()}
              >
                {uploading ? 'Uploading audio...' : 'Record Voice Memo'}
              </button>
              <button
                type="button"
                className="nc-btn"
                disabled={uploading}
                onClick={() => fileInputRef.current?.click()}
              >
                Upload Audio File
              </button>
              <input
                ref={fileInputRef}
                type="file"
                accept="audio/*"
                style={{ display: 'none' }}
                onChange={(e) => {
                  const picked = e.target.files?.[0];
                  e.target.value = '';
                  if (!picked) return;
                  void uploadBlob(picked, picked.name, picked.type || 'audio/mpeg', 0);
                }}
              />
            </div>
          )}
          {recError && <div className="nc-mermaid-error">{recError}</div>}
        </div>
      ) : (
        <div className="nc-mono-meta">Empty audio block</div>
      )}
    </NodeViewWrapper>
  );
}

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    audioBlock: {
      insertAudioBlock: () => ReturnType;
    };
  }
}

export const AudioBlockExtension = Node.create<AudioBlockOptions>({
  name: 'audioBlock',
  group: 'block',
  atom: true,

  addOptions() {
    return {
      onUpload: undefined,
      onNotify: undefined,
    };
  },

  addAttributes() {
    return {
      src: { default: '' },
      attachmentId: { default: '' },
      filename: { default: 'voice-note.webm' },
      mimeType: { default: 'audio/webm' },
      sizeBytes: { default: 0 },
      durationSec: { default: 0 },
      title: { default: 'Voice Memo' },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="audio-block"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'audio-block' })];
  },

  addCommands() {
    return {
      insertAudioBlock:
        () =>
        ({ commands }) =>
          commands.insertContent({ type: this.name }),
    };
  },

  addNodeView() {
    return ReactNodeViewRenderer(AudioBlockView);
  },
});
