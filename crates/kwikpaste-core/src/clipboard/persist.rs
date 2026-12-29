//! 监听和手动采集共用的去重、自动分组与入库通知。
use crate::app_ids::contains_app;
use crate::db::apps::upsert_app;
use crate::db::items::{upsert_item, UpsertResult};
use crate::db::models::{ClipboardApp, ClipboardItem};
use crate::error::Result;
use crate::events::CoreEvent;
use crate::root::CoreInner;
use crate::settings::AutoGroupRule;

/// 写入剪贴板的应用命中的第一条自动分组规则指向的分组。
pub(crate) fn auto_group(rules: &[AutoGroupRule], app_id: &str) -> Option<String> {
    rules
        .iter()
        .find(|rule| rule.enabled && contains_app(&rule.app_ids, app_id))
        .map(|rule| rule.group_id.clone())
}

/// 应用 upsert 失败不阻断条目入库——清掉 `source_app_id` 后继续，避免单次系统调用抽风丢内容。
pub(crate) async fn persist_and_notify(
    core: &CoreInner,
    item: &ClipboardItem,
    source_app: Option<&ClipboardApp>,
) -> Result<UpsertResult> {
    let mut item_to_write = std::borrow::Cow::Borrowed(item);
    if let Some(src) = source_app {
        if let Err(err) = upsert_app(&core.db.pool().await, src).await {
            log::warn!("clipboard source app upsert failed ({}): {err}", src.id);
            item_to_write.to_mut().source_app_id = None;
        }
    }
    let result = store(core, &item_to_write).await?;
    core.set_current_item(&result.id);
    let feedback = core.settings.copy_feedback();
    if feedback.copy_sound {
        core.platform().play_copy_sound(
            feedback.copy_sound_tone,
            feedback.copy_sound_volume.min(100),
        );
    }
    Ok(result)
}

/// 序列化去重和写入，避免并发事件同时通过查重。
async fn store(core: &CoreInner, item: &ClipboardItem) -> Result<UpsertResult> {
    // 连接池在拿到锁之后再取：切换存储位置、覆盖导入换库期间持有这把锁，等它们换完拿到的是新库。
    let result = {
        let _serial = core.upsert_lock.lock().await;
        let pool = core.db.pool().await;
        upsert_item(&pool, item).await?
    };
    if !result.deduplicated {
        super::cleanup::notify_inserted(core);
    }
    core.events.emit(CoreEvent::ClipboardUpserted {
        id: result.id.clone(),
        kind: item.kind,
        deduplicated: result.deduplicated,
        group_id: if result.deduplicated {
            None
        } else {
            item.group_id.clone()
        },
    });
    Ok(result)
}
