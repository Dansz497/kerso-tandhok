const rupiah = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 0 });
const jakarta = new Intl.DateTimeFormat('id-ID', {
  dateStyle: 'medium', timeStyle: 'short', timeZone: 'Asia/Jakarta',
});

export const money = (amount: number) => `Rp${rupiah.format(amount)}`;
export const dateTime = (value: string) => `${jakarta.format(new Date(value))} WIB`;

export function whatsapp(number: string | null | undefined, message?: string) {
  if (!number) return null;
  const digits = number.replace(/\D/g, '').replace(/^0/, '62');
  if (!/^\d{8,15}$/.test(digits)) return null;
  return `https://wa.me/${digits}${message ? `?text=${encodeURIComponent(message)}` : ''}`;
}
