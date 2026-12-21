export const routes = {
  home: '/',
  menu: '/#menu',
  checkout: '/checkout',
  tickets: '/pesanan',
  ticket: (token: string) => `/pesanan/${encodeURIComponent(token)}`,
  admin: '/admin',
  promotion: '/promo',
};
