use laravel::db::seeder;
use laravel::model::create;

use crate::models::Setting;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    if Setting::query().count().await? == 0 {
        create!(Setting {}).await?;
    }

    Ok(())
}
