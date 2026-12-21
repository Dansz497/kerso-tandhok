'use client';

import { useState } from 'react';
import { cartLine, type CartLine } from '@/features/cart/model';
import { money } from '@/lib/format';
import { MenuPhoto } from './menu-photo';
import { RollingPrice } from './rolling-price';
import type { Menu } from './types';
import styles from './menu.module.css';

export function MenuPicker({ menu, onAdd }: { menu: Menu; onAdd: (line: CartLine) => void }) {
  const available = menu.variants.filter(variant => variant.is_available);
  const [choice, setChoice] = useState(available.find(variant => variant.is_default)?.id ?? available[0]?.id ?? null);
  const [count, setCount] = useState(1);
  const [notes, setNotes] = useState('');
  const variant = available.find(item => item.id === choice) ?? null;
  const price = variant?.effective_price ?? menu.base_price;

  return (
    <form className="stack" onSubmit={e => { e.preventDefault(); onAdd(cartLine(menu, variant, count, notes)); }}>
      <div className={styles.detailPhoto}><MenuPhoto menu={menu} /></div>
      {menu.description && <p>{menu.description}</p>}
      {menu.variants.length > 0 && (
        <fieldset className="stack">
          <legend>Pilih varian</legend>
          {menu.variants.map(option => (
            <label className={`split ${styles.choice}`} key={option.id}>
              <span className="row"><input type="radio" name="variant" checked={choice === option.id} disabled={!option.is_available} onChange={() => setChoice(option.id)} />{option.name}</span>
              <span className="number">{option.is_available ? money(option.effective_price) : 'Habis'}</span>
            </label>
          ))}
        </fieldset>
      )}
      <label className="field">Catatan <textarea value={notes} onChange={e => setNotes(e.target.value)} maxLength={255} placeholder="Misalnya sambal pisah" /></label>
      <div className={`split ${styles.pickerActions}`}>
        <div className="row">
          <button className="btn outline" type="button" aria-label="Kurangi jumlah" disabled={count === 1} onClick={() => setCount(n => n - 1)}>−</button>
          <output className="number" aria-label="Jumlah">{count}</output>
          <button className="btn outline" type="button" aria-label="Tambah jumlah" disabled={count === 99} onClick={() => setCount(n => n + 1)}>+</button>
        </div>
        <button className="btn primary" disabled={!menu.is_available || (menu.variants.length > 0 && !variant)}>
          Tambah · <RollingPrice amount={price * count} />
        </button>
      </div>
    </form>
  );
}
