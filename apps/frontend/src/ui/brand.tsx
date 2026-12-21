import Image from 'next/image';
import Link from 'next/link';
import { routes } from '@/config/routes';
import styles from './brand.module.css';

export function Brand({ dark = false }: { dark?: boolean }) {
  return (
    <Link
      href={routes.home}
      className={styles.brand}
      data-dark={dark}
      aria-label="Beranda Kerso Tandhok"
    >
      <Image src="/mark.svg" width={24} height={24} alt="" unoptimized />
      Kerso Tandhok
    </Link>
  );
}
