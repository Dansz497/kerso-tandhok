use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::Order;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    Guest,
    Member,
    Admin,
    Webhook,
    System,
}

#[model]
pub struct OrderEvent {
    pub id: i64,
    pub order_id: i64,
    pub event_type: String,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    #[default]
    pub actor_type: ActorType,
    pub payload: Option<Value>,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}
