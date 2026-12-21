import type { Menu, Variant } from '@/features/catalog/types';
import type { ItemInput } from '@/features/orders/types';

export interface CartLine extends ItemInput {
  key: string;
  name: string;
  variant: string | null;
  price: number;
}

export const maxCartLines = 50;

export function cartLine(menu: Menu, variant: Variant | null, quantity: number, note: string): CartLine {
  const notes = note.trim().slice(0, 255) || null;
  return {
    key: JSON.stringify([menu.id, variant?.id ?? null, notes]),
    name: menu.name,
    variant: variant?.name ?? null,
    price: variant?.effective_price ?? menu.base_price,
    quantity,
    notes,
    menu_id: menu.id,
    menu_variant_id: variant?.id ?? null,
  };
}

export function addLine(lines: CartLine[], item: CartLine) {
  if (lines.some(line => line.key === item.key)) {
    return lines.map(line => line.key === item.key ? { ...item, quantity: Math.min(99, line.quantity + item.quantity) } : line);
  }
  return lines.length < maxCartLines ? [...lines, item] : lines;
}

export const cartTotal = (lines: CartLine[]) => lines.reduce((total, line) => total + line.price * line.quantity, 0);
export const itemInput = ({ menu_id, menu_variant_id, quantity, notes }: CartLine): ItemInput => ({ menu_id, menu_variant_id, quantity, notes });

export function validLine(value: unknown): value is CartLine {
  if (typeof value !== 'object' || value === null) return false;
  const line = value as CartLine;
  return typeof line.key === 'string' && typeof line.name === 'string' && Number.isSafeInteger(line.menu_id)
    && (line.menu_variant_id === null || Number.isSafeInteger(line.menu_variant_id))
    && (line.variant === null || typeof line.variant === 'string')
    && Number.isSafeInteger(line.price) && line.price >= 0 && Number.isInteger(line.quantity)
    && line.quantity >= 1 && line.quantity <= 99 && (line.notes === null || typeof line.notes === 'string');
}
