import type { MetadataRoute } from 'next';

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: 'Kerso Tandhok', short_name: 'Kerso Tandhok', lang: 'id', start_url: '/',
    display: 'standalone', background_color: '#fdfefe', theme_color: '#211811',
    icons: [{ src: '/favicon.svg', sizes: 'any', type: 'image/svg+xml' }],
  };
}
