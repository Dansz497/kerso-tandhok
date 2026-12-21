import { CustomerNav } from '@/features/landing/customer-nav';

export default function CustomerLayout({ children }: { children: React.ReactNode }) {
  return <><a className="skip btn primary" href="#utama">Ke konten utama</a><CustomerNav />{children}</>;
}
