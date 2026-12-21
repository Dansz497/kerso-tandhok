use laravel::prelude::*;
use laravel::queue::Queueable;
use laravel::workflow::{Run, workflow};

use crate::actions::orders;

#[derive(Queueable)]
pub struct AwaitOrderPayment {
    pub order_id: i64,
    pub wait_seconds: i64,
}

#[workflow(name = "orders.await_payment")]
impl AwaitOrderPayment {
    async fn handle(self, run: &Run) -> laravel::Result<bool> {
        run.sleep(self.wait_seconds.seconds()).await?;

        run.step("expire if unpaid", orders::expire_if_unpaid(self.order_id))
            .await
    }
}

#[derive(Queueable)]
pub struct AwaitAddonPayment {
    pub addon_id: i64,
    pub wait_seconds: i64,
}

#[workflow(name = "orders.await_addon_payment")]
impl AwaitAddonPayment {
    async fn handle(self, run: &Run) -> laravel::Result<bool> {
        run.sleep(self.wait_seconds.seconds()).await?;

        run.step(
            "expire addon if unpaid",
            orders::expire_addon_if_unpaid(self.addon_id),
        )
        .await
    }
}

#[derive(Queueable)]
pub struct AwaitDeliverySwitchPayment {
    pub order_id: i64,
    pub wait_seconds: i64,
}

#[workflow(name = "orders.await_delivery_switch")]
impl AwaitDeliverySwitchPayment {
    async fn handle(self, run: &Run) -> laravel::Result<bool> {
        run.sleep(self.wait_seconds.seconds()).await?;

        run.step(
            "revert pending delivery switch",
            orders::revert_pending_delivery_switch(self.order_id),
        )
        .await
    }
}
