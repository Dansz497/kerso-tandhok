'use client';

import { useEffect, useId, useRef, useState } from 'react';
import styles from './dialog.module.css';

export function Dialog({ title, onClose, children, slide = false, exiting = false, dismissDisabled = false }: {
  title: string;
  onClose: () => void;
  children: React.ReactNode;
  slide?: boolean;
  exiting?: boolean;
  dismissDisabled?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [dismissed, setDismissed] = useState(false);
  const closing = exiting || dismissed;

  useEffect(() => {
    const dialog = ref.current;
    const opener = document.activeElement;
    dialog?.showModal();
    if (dialog && slide) {
      // Apply the off-screen style before starting the transition.
      void getComputedStyle(dialog).translate;
      dialog.dataset.entered = 'true';
    }
    return () => {
      dialog?.close();
      if (dialog) delete dialog.dataset.entered;
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, [slide]);

  useEffect(() => {
    if (!closing || !ref.current) return;
    let mounted = true;
    const animations = ref.current.getAnimations();
    void Promise.allSettled(animations.map(animation => animation.finished)).then(() => {
      if (mounted) onClose();
    });
    return () => { mounted = false; };
  }, [closing, onClose]);

  function close() {
    if (closing || dismissDisabled) return;
    if (slide) {
      setDismissed(true);
      return;
    }
    ref.current?.close();
    onClose();
  }

  return (
    <dialog ref={ref} className={styles.dialog} aria-labelledby={id} inert={closing}
      data-slide={slide || undefined} data-exiting={closing || undefined}
      onCancel={event => { event.preventDefault(); close(); }}>
      <div className={`split ${styles.header}`}>
        <h2 id={id}>{title}</h2>
        <button type="button" className="btn outline" onClick={close} disabled={dismissDisabled}>Tutup</button>
      </div>
      {children}
    </dialog>
  );
}
