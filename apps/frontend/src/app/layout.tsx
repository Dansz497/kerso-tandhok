import type { Metadata } from 'next';
import '@fontsource-variable/plus-jakarta-sans';
import './globals.css';

export const metadata: Metadata = {
  title: { default: 'Kerso Tandhok', template: '%s | Kerso Tandhok' },
  description: 'Pesan soto langsung dari Kerso Tandhok. Bisa diantar atau ambil sendiri.',
  icons: { icon: '/favicon.svg' },
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return <html lang="id"><body>{children}</body></html>;
}
