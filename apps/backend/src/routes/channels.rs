use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::models::User;

pub fn routes(channel: &mut Channels) {
    // Full WebSocket stream is restricted to authenticated admins (anti-spam guardrail).
    channel.private("admin.orders", admin_orders);
}

async fn admin_orders(user: Authenticated<User>) -> bool {
    user.is_admin
}
