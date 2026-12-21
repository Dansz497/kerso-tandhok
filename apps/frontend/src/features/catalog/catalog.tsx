'use client';

import { useCallback, useRef, useState } from 'react';
import { addLine, maxCartLines, type CartLine } from '@/features/cart/model';
import { writeCart } from '@/features/cart/storage';
import { money } from '@/lib/format';
import { Dialog } from '@/ui/dialog';
import { MenuPhoto } from './menu-photo';
import { MenuPicker } from './menu-picker';
import type { Category, Menu } from './types';
import styles from './menu.module.css';

const filters = [['semua', 'Semua'], ['makanan', 'Makanan'], ['minuman', 'Minuman']] as const;

export function Catalog({ menus, canOrder, unavailable = false }: { menus: Menu[]; canOrder: boolean; unavailable?: boolean }) {
  const [category, setCategory] = useState<Category | 'semua'>('semua');
  const [active, setActive] = useState<Menu | null>(null);
  const [exiting, setExiting] = useState(false);
  const [announcement, setAnnouncement] = useState('');
  const adding = useRef(false);
  const visible = category === 'semua' ? menus : menus.filter(menu => menu.category === category);

  const closePicker = useCallback(() => {
    adding.current = false;
    setExiting(false);
    setActive(null);
  }, []);

  function addToCart(line: CartLine) {
    if (adding.current) return;
    adding.current = true;
    let added = false;
    writeCart(items => {
      const next = addLine(items, line);
      added = next !== items;
      return next;
    });
    setExiting(true);
    setAnnouncement(added ? `${line.name} ditambahkan ke keranjang.` : `Keranjang penuh. Maksimal ${maxCartLines} baris pesanan.`);
  }

  return (
    <section id="menu" className={`wrap ${styles.catalog}`} aria-labelledby="menu-heading">
      <h2 id="menu-heading">Menu Hari Ini</h2>
      <div className={styles.filters} role="group" aria-label="Kategori menu">
        {filters.map(([value, label]) => (
          <button key={value} aria-pressed={category === value} type="button" onClick={() => setCategory(value)}>{label}</button>
        ))}
      </div>
      <div className={styles.grid}>
        {visible.map(menu => {
          const hasStock = menu.is_available && (!menu.variants.length || menu.variants.some(option => option.is_available));
          return (
            <article key={menu.id} className={styles.card}>
              <MenuPhoto menu={menu} />
              <div className={styles.cardInfo}>
                <h3>{menu.name}</h3>
                <p className="muted">{menu.description || menu.badge || (menu.variants.length ? 'Pilihan varian' : ' ')}</p>
              </div>
              <div className={styles.cardActions}>
                <strong className="number">{money(menu.base_price)}</strong>
                <button className="btn outline" disabled={!hasStock || !canOrder} onClick={() => setActive(menu)}>
                  {!hasStock ? 'Habis' : 'Tambah'}
                </button>
              </div>
            </article>
          );
        })}
      </div>
      {!visible.length && <p className="notice">{unavailable ? 'Menu belum bisa dimuat. Muat ulang halaman.' : category === 'semua' ? 'Menu belum tersedia.' : 'Belum ada menu dalam kategori ini.'}</p>}
      <p role="status" className={styles.feedback}>{announcement}</p>
      {active && (
        <Dialog title={active.name} onClose={closePicker} slide exiting={exiting}>
          <MenuPicker menu={active} onAdd={addToCart} />
        </Dialog>
      )}
    </section>
  );
}
