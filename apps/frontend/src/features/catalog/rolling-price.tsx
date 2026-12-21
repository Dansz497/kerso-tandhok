import { money } from '@/lib/format';
import styles from './menu.module.css';

const digits = Array.from({ length: 10 }, (_, digit) => digit);

export function RollingPrice({ amount }: { amount: number }) {
  const label = money(amount);
  const positions = Array.from(label.slice(2)).reverse();

  return (
    <span className={styles.rollingPrice}>
      <span className="sr-only">{label}</span>
      <span aria-hidden="true">Rp{positions.map((character, place) => /[0-9]/.test(character) ? (
        <span className={styles.digitWindow} key={place}>
          <span className={styles.digitReel} style={{ translate: `0 ${-Number(character) * 10}%` }}>
            {digits.map(digit => <span key={digit}>{digit}</span>)}
          </span>
        </span>
      ) : <span key={place}>{character}</span>).reverse()}</span>
    </span>
  );
}
