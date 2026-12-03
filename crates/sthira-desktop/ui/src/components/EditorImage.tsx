import { useEffect, useRef, useState } from 'react';
import '../styles/page-media.css';

/** Keep HTML img elements out of Linux's editable accessibility text tree.
 * WebKitGTK can abort when mapping a Unicode caret past an embedded image:
 * https://bugs.webkit.org/show_bug.cgi?id=279313
 * A labelled attachment group avoids both HTML img and the affected AX image role.
 * This changes only the node view; the document still stores a normal image.
 */
export function EditorImage({ src, alt, onError }: {
  src: string;
  alt: string;
  onError?: () => void;
}) {
  const linux = /Linux/i.test(navigator.userAgent);
  const [size, setSize] = useState<{ src: string; width: number; height: number } | null>(null);
  const [failedSource, setFailedSource] = useState<string | null>(null);
  const errorHandler = useRef(onError);
  errorHandler.current = onError;

  useEffect(() => {
    if (!linux) return;
    let alive = true;
    const image = new window.Image();
    image.onload = () => {
      if (!alive) return;
      setSize({ src, width: image.naturalWidth, height: image.naturalHeight });
      setFailedSource(null);
    };
    image.onerror = () => {
      if (!alive) return;
      setFailedSource(src);
      errorHandler.current?.();
    };
    image.src = src;
    return () => {
      alive = false;
      image.onload = null;
      image.onerror = null;
    };
  }, [linux, src]);

  if (!linux) return <img src={src} alt={alt} onError={onError} />;
  if (failedSource === src) return <span role="status">This image is unavailable. Its saved reference was kept.</span>;
  if (!size || size.src !== src) return <span role="status">Loading image…</span>;
  return <div
    role="group"
    aria-label={`Image: ${alt}`}
    className="document-editor-image"
    style={{
      width: Math.min(size.width, size.width * 640 / Math.max(1, size.height)),
      aspectRatio: `${size.width} / ${Math.max(1, size.height)}`,
      backgroundImage: `url(${JSON.stringify(src)})`,
    }}
  />;
}
