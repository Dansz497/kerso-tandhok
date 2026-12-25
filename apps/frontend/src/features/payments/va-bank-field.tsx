import type { VaBank } from '@/features/orders/types';

const banks: Record<VaBank, string> = {
  bca: 'BCA',
  bni: 'BNI',
  bri: 'BRI',
  permata: 'Permata',
};

export function VaBankField({ value, onChange, disabled }: {
  value: VaBank;
  onChange: (bank: VaBank) => void;
  disabled?: boolean;
}) {
  return (
    <label className="field">
      Bank Virtual Account
      <select name="va_bank" value={value} onChange={event => onChange(event.target.value as VaBank)} disabled={disabled}>
        {Object.entries(banks).map(([bank, name]) => <option key={bank} value={bank}>{name}</option>)}
      </select>
    </label>
  );
}
