import { catalogApi } from '@/di/services';
import { Catalog } from '@/features/catalog/catalog';
import { Hero } from '@/features/landing/hero';
import { FulfillmentInfo, Offers, OrderingInfo, Support } from '@/features/landing/sections';

export const dynamic = 'force-dynamic';

export default async function Home() {
  const [storeResult, menusResult] = await Promise.allSettled([catalogApi.store(), catalogApi.menus()]);
  const store = storeResult.status === 'fulfilled' ? storeResult.value : null;
  return (
    <main id="utama">
      <Hero store={store} />
      <Catalog menus={menusResult.status === 'fulfilled' ? menusResult.value : []} unavailable={menusResult.status === 'rejected'} canOrder={store?.is_open === true} />
      <Offers />
      <FulfillmentInfo store={store} />
      <OrderingInfo />
      <Support store={store} />
    </main>
  );
}
