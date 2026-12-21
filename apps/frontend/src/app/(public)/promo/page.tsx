import { env } from '@/config/env';
import { catalogApi } from '@/di/services';
import { MemberPromo } from '@/features/promo/member-promo';

export const metadata = { title: 'Promo Member' };

export default async function Promotion({ searchParams }: { searchParams: Promise<{ auth?: string | string[] }> }) {
  const [store, query] = await Promise.all([catalogApi.store().catch(() => null), searchParams]);
  const auth = store?.auth;
  const googleUrl = auth?.google_configured && auth.google_redirect_path === '/auth/google/redirect'
    ? new URL(auth.google_redirect_path, env.apiUrl).href : null;
  const message = query.auth === 'cancelled' ? 'Login Google dibatalkan. Anda bisa coba lagi.'
    : query.auth === 'unverified_email' ? 'Email Google perlu diverifikasi.' : null;

  return <MemberPromo otpAvailable={auth?.whatsapp_otp === true} googleUrl={googleUrl} oauthMessage={message} />;
}
