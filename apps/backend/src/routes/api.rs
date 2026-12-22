use laravel::cookie::EncryptCookies;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::session::StartSession;
use serde_json::json;

use crate::http::handlers::{
    admin, delivery_quotes, member_auth, menus, order_addons, order_cancellations, order_switches, orders,
    payment_webhooks, store,
};
use crate::http::middleware::ensure_admin;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/store", store::show);
    route.get("/menus", menus::index);
    route
        .post("/delivery-quotes", delivery_quotes::store)
        .middleware(Throttle::per_minute(60).bucket("delivery-quotes"));

    route
        .post("/orders", orders::store)
        .middleware(EncryptCookies::default())
        .middleware(StartSession)
        .middleware(Throttle::per_minute(20).bucket("orders"));
    route.get("/orders/{order}", orders::show);
    route
        .post("/orders/{order}/addons", order_addons::store)
        .middleware(EncryptCookies::default())
        .middleware(StartSession)
        .middleware(Throttle::per_minute(20).bucket("order-addons"));
    route
        .post("/orders/{order}/fulfillment-switches", order_switches::store)
        .middleware(EncryptCookies::default())
        .middleware(StartSession)
        .middleware(Throttle::per_minute(20).bucket("order-switches"));
    route
        .post("/orders/{order}/cancel", order_cancellations::store)
        .middleware(EncryptCookies::default())
        .middleware(StartSession)
        .middleware(Throttle::per_minute(20).bucket("order-cancels"));

    route.post("/webhooks/payments/{provider}", payment_webhooks::store);

    route.prefix("/auth").group(|route| {
        route
            .post("/whatsapp/otp", member_auth::request_whatsapp_otp)
            .middleware(Throttle::per_minute(5).bucket("whatsapp-otp"));

        route
            .middleware(EncryptCookies::default())
            .middleware(StartSession)
            .group(|route| {
                route
                    .post("/whatsapp/verify", member_auth::verify_whatsapp_otp)
                    .middleware(Throttle::per_minute(10).bucket("whatsapp-otp-verify"));
                route.post("/logout", member_auth::destroy);
            });
    });

    route
        .middleware(EncryptCookies::default())
        .middleware(StartSession)
        .group(|route| {
            route.get("/me", member_auth::show);
            route.get("/me/orders", member_auth::orders_index);
        });

    route
        .prefix("/admin")
        .middleware(EncryptCookies::default())
        .middleware(StartSession)
        .group(|route| {
            route.post("/login", admin::sessions::store);

            route.middleware(ensure_admin).group(|route| {
                route.get("/me", admin::sessions::show);
                route.post("/logout", admin::sessions::destroy);

                route.get("/settings", admin::settings::show);
                route.patch("/settings", admin::settings::update);

                route.get("/menus", admin::menus::index);
                route.post("/menus", admin::menus::store);
                route.patch("/menus/{menu}", admin::menus::update);
                route.delete("/menus/{menu}", admin::menus::destroy);
                route.post("/menus/{menu}/image", admin::menu_images::store);

                route.post("/menus/{menu}/variants", admin::menu_variants::store);
                route.patch("/menus/{menu}/variants/{menu_variant}", admin::menu_variants::update);
                route.delete("/menus/{menu}/variants/{menu_variant}", admin::menu_variants::destroy);

                route.get("/orders", admin::orders::index);
                route.patch("/orders/{order}/status", admin::order_statuses::update);
                route.patch("/orders/{order}/out-of-radius", admin::out_of_radius_orders::update);
            });
        });
}
