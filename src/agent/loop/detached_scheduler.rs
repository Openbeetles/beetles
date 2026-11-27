use super::*;

pub(super) fn is_long_term_memory_refresh_job(msg: &PcMsg) -> bool {
    msg.ingress == IngressKind::System && msg.channel.as_ref() == CHANNEL_LONG_TERM_MEMORY_REFRESH
}

pub(super) fn is_post_reply_maintenance_job(msg: &PcMsg) -> bool {
    msg.ingress == IngressKind::System && msg.channel.as_ref() == CHANNEL_POST_REPLY_MAINTENANCE
}

pub(super) fn is_idle_memory_forge_job(msg: &PcMsg) -> bool {
    msg.ingress == IngressKind::System && msg.channel.as_ref() == CHANNEL_IDLE_MEMORY_FORGE
}

pub(super) fn is_self_runtime_job(msg: &PcMsg) -> bool {
    msg.ingress == IngressKind::System && msg.channel.as_ref() == CHANNEL_SELF_RUNTIME
}

pub(super) fn is_operator_maintenance_job(msg: &PcMsg) -> bool {
    msg.ingress == IngressKind::System && msg.channel.as_ref() == CHANNEL_OPERATOR_MAINTENANCE
}

pub(super) fn is_lane_background_job(msg: &PcMsg) -> bool {
    is_long_term_memory_refresh_job(msg)
        || is_post_reply_maintenance_job(msg)
        || is_idle_memory_forge_job(msg)
        || is_self_runtime_job(msg)
        || is_operator_maintenance_job(msg)
        || is_detached_work_wake(msg)
}

pub(super) fn should_persist_background_job_as_detached(
    msg: &PcMsg,
    profile: crate::memory::MemoryProfile,
) -> bool {
    if matches!(profile, crate::memory::MemoryProfile::Embedded)
        && is_lane_background_job(msg)
        && !is_detached_work_wake(msg)
    {
        return false;
    }
    true
}

pub(super) const BACKGROUND_DEFER_DELAY_MS: u64 = 1_000;
pub(super) const DETACHED_WAKE_RETRY_DELAY_MS: u64 = 250;
pub(super) const IDLE_SELF_RUNTIME_RETRY_DELAY_MS: u64 = 5_000;

pub(super) fn append_background_defer_workflow_audit(
    channel: &str,
    chat_id: &str,
    trigger: crate::runtime::WorkflowTrigger,
    workflow: crate::runtime::WorkflowKind,
    rationale: &str,
) {
    crate::runtime::append_workflow_audit(
        crate::runtime::WorkflowAuditRecord::new(
            workflow,
            trigger,
            crate::runtime::WorkflowDisposition::DeferUntil,
            crate::runtime::WorkflowEffect::EnqueueSystemJob,
            crate::runtime::WorkflowRecoveryPolicy::DropOnModeExit,
            rationale,
            crate::util::current_unix_secs(),
        )
        .with_target(None, Some(channel), Some(chat_id)),
    );
}

pub(super) fn post_reply_quiet_delay_ms() -> Option<u64> {
    crate::runtime::system_work::post_reply_quiet_window_remaining_ms(
        crate::util::current_unix_secs(),
        crate::metrics::snapshot().last_active_epoch_secs,
    )
}

pub(super) fn is_detached_work_wake(msg: &PcMsg) -> bool {
    msg.ingress == IngressKind::System && msg.channel.as_ref() == CHANNEL_DETACHED_WORK_WAKE
}

pub(super) fn detached_work_key_for_msg(msg: &PcMsg) -> Option<crate::agent::DetachedWorkKey> {
    let chat_id = msg.chat_id.as_ref();
    match msg.channel.as_ref() {
        CHANNEL_LONG_TERM_MEMORY_REFRESH => Some(crate::agent::DetachedWorkKey::new(
            "memory_refresh",
            chat_id,
            crate::agent::DetachedJobKind::LongTermMemoryRefresh,
        )),
        CHANNEL_POST_REPLY_MAINTENANCE => {
            let payload: PostReplyMaintenanceJobPayload =
                serde_json::from_str(&msg.content).ok()?;
            let owner_channel = if payload.source_channel.trim().is_empty() {
                "post_reply_maintenance".to_string()
            } else {
                payload.source_channel
            };
            Some(crate::agent::DetachedWorkKey::new(
                owner_channel,
                chat_id,
                crate::agent::DetachedJobKind::PostReplyMaintenance,
            ))
        }
        CHANNEL_IDLE_MEMORY_FORGE => {
            let owner_channel = serde_json::from_str::<serde_json::Value>(&msg.content)
                .ok()
                .and_then(|value| {
                    value
                        .get("source_channel")
                        .and_then(|field| field.as_str())
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(ToOwned::to_owned)
                })
                .unwrap_or_else(|| "idle_memory_forge".to_string());
            Some(crate::agent::DetachedWorkKey::new(
                owner_channel,
                chat_id,
                crate::agent::DetachedJobKind::IdleMemoryForge,
            ))
        }
        CHANNEL_SELF_RUNTIME => {
            let payload: crate::memory::SelfRuntimeJobPayload =
                serde_json::from_str(&msg.content).ok()?;
            let owner_channel = if payload.source_channel.trim().is_empty() {
                format!("self_runtime:{chat_id}")
            } else {
                payload.source_channel
            };
            Some(crate::agent::DetachedWorkKey::new(
                owner_channel,
                chat_id,
                match payload.trigger {
                    crate::memory::SelfRuntimeTrigger::PostReply => {
                        crate::agent::DetachedJobKind::SelfRuntimePostReply
                    }
                    crate::memory::SelfRuntimeTrigger::IdleTick => {
                        crate::agent::DetachedJobKind::SelfRuntimeIdleTick
                    }
                    crate::memory::SelfRuntimeTrigger::OperatorRequested => {
                        crate::agent::DetachedJobKind::OperatorMaintenance
                    }
                },
            ))
        }
        CHANNEL_OPERATOR_MAINTENANCE => {
            let request: crate::runtime::OperatorMaintenanceRequest =
                serde_json::from_str(&msg.content).ok()?;
            let owner_channel = request
                .channel
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or("operator_maintenance");
            Some(crate::agent::DetachedWorkKey::new(
                owner_channel,
                request.queue_chat_id(),
                crate::agent::DetachedJobKind::OperatorMaintenance,
            ))
        }
        _ => None,
    }
}

pub(super) fn adopt_background_job_as_detached(
    store: &dyn crate::agent::DetachedWorkStore,
    msg: &PcMsg,
    reason: &str,
) -> Result<bool> {
    let Some(key) = detached_work_key_for_msg(msg) else {
        return Ok(false);
    };
    crate::agent::upsert_detached_work_job(store, key, msg, 0, reason).map(|_| true)
}

pub(super) fn wake_due_detached_background_work(
    store: &dyn crate::agent::DetachedWorkStore,
    system_inbound_tx: &SystemInboundTx,
    limit: usize,
) {
    let now_ms = crate::agent::current_unix_ms();
    let due_records = match crate::agent::due_detached_work_records(store, now_ms, limit) {
        Ok(records) => records,
        Err(error) => {
            log::warn!("[agent] detached wake scan failed: {}", error);
            return;
        }
    };
    for record in due_records {
        match store.mark_queued(&record.key, record.revision) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(error) => {
                log::warn!(
                    "[agent] detached wake queue mark failed chat_id={} kind={:?}: {}",
                    record.key.owner_chat_id,
                    record.key.kind,
                    error
                );
                continue;
            }
        }
        let wake = crate::agent::DetachedWorkWake {
            key: record.key.clone(),
            revision: record.revision,
        };
        let body = match serde_json::to_string(&wake) {
            Ok(body) => body,
            Err(error) => {
                log::warn!("[agent] detached wake serialize failed: {}", error);
                let _ = store.reschedule(
                    &record.key,
                    record.revision,
                    now_ms.saturating_add(DETACHED_WAKE_RETRY_DELAY_MS),
                    "detached_wake_serialize_failed",
                );
                continue;
            }
        };
        let wake_msg =
            match PcMsg::new_system(CHANNEL_DETACHED_WORK_WAKE, &record.key.owner_chat_id, body) {
                Ok(msg) => msg,
                Err(error) => {
                    log::warn!("[agent] detached wake build failed: {}", error);
                    let _ = store.reschedule(
                        &record.key,
                        record.revision,
                        now_ms.saturating_add(DETACHED_WAKE_RETRY_DELAY_MS),
                        "detached_wake_build_failed",
                    );
                    continue;
                }
            };
        if system_inbound_tx.try_send(wake_msg).is_err() {
            let _ = store.reschedule(
                &record.key,
                record.revision,
                now_ms.saturating_add(DETACHED_WAKE_RETRY_DELAY_MS),
                "detached_wake_enqueue_failed",
            );
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct PostReplyMaintenanceJobPayload {
    pub(super) ingress: IngressKind,
    pub(super) source_channel: String,
    pub(super) user_content: String,
    pub(super) reply_content: String,
    pub(super) tool_calls: u32,
    #[serde(default)]
    pub(super) external_content_used: bool,
    #[serde(default)]
    pub(super) prompt_recall_intent: crate::memory::PromptRecallIntent,
    #[serde(default)]
    pub(super) runtime_skill_selected_ids: Vec<String>,
    #[serde(default)]
    pub(super) task_learning_selected_ids: Vec<String>,
    #[serde(default)]
    pub(super) reuse_outcome: crate::skills::RuntimeSkillReuseOutcome,
    #[serde(default)]
    pub(super) reuse_outcome_note: String,
    #[serde(default)]
    pub(super) first_deferred_at_ms: u64,
    pub(super) now_secs: u64,
}

impl PostReplyMaintenanceJobPayload {
    pub(super) fn from_turn(
        msg: &PcMsg,
        reply_content: &str,
        tool_calls: u32,
        external_content_used: bool,
        prompt_recall_intent: crate::memory::PromptRecallIntent,
        runtime_skill_selected_ids: &[String],
        task_learning_selected_ids: &[String],
        reuse_outcome: crate::skills::RuntimeSkillReuseOutcome,
        reuse_outcome_note: &str,
    ) -> Self {
        Self {
            ingress: msg.ingress,
            source_channel: msg.channel.to_string(),
            user_content: truncate_content_to_max(
                &msg.content,
                POST_REPLY_MAINTENANCE_USER_PREVIEW_CHARS,
            )
            .into_owned(),
            reply_content: truncate_content_to_max(
                reply_content,
                POST_REPLY_MAINTENANCE_REPLY_PREVIEW_CHARS,
            )
            .into_owned(),
            tool_calls,
            external_content_used,
            prompt_recall_intent,
            runtime_skill_selected_ids: runtime_skill_selected_ids.to_vec(),
            task_learning_selected_ids: task_learning_selected_ids.to_vec(),
            reuse_outcome,
            reuse_outcome_note: truncate_content_to_max(reuse_outcome_note, 120).into_owned(),
            first_deferred_at_ms: now_unix_ms(),
            now_secs: crate::util::current_unix_secs(),
        }
    }
}
