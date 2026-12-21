'use client';

import { useEffect, useId, useRef } from 'react';
import styles from './dialog.module.css';

export function Dialog({ title, onClose, children }: { title: string; onClose: () => void; children: React.ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();

  useEffect(() => {
    const dialog = ref.current;
    const opener = document.activeElement;
    dialog?.showModal();
    return () => {
      dialog?.close();
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, []);

  function close() {
    ref.current?.close();
    onClose();
  }

  return (
    <dialog ref={ref} className={styles.dialog} aria-labelledby={id} onCancel={(e) => { e.preventDefault(); close(); }}>
      <div className={`split ${styles.header}`}>
        <h2 id={id}>{title}</h2>
        <button type="button" className="btn outline" onClick={close}>Tutup</button>
      </div>
      {children}
    </dialog>
  );
}
