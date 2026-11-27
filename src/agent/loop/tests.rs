use super::*;
use crate::agent::DetachedWorkStore;
use crate::error::Result;
use crate::llm::{LlmHttpClient, LlmModelCompat, LlmResponse, StopReason, ToolChoicePolicy};
use crate::memory::{
    AutonomyStrategyStore, ExecutionState, ExecutionStateStore, FeltSignificanceStore,
    ImportantMessageStore, InnerConflictStore, InnerLifeStore, LongTermMemoryDraft,
    LongTermMemoryEntry, LongTermMemoryExtractionState, LongTermMemoryExtractionStateStore,
    LongTermMemorySlot, LongTermMemoryStore, MemoryStore, MentalPrivacyState, MentalPrivacyStore,
    OuterVoiceStore, PendingRetryStore, PrivateDocStore, PrivateGardenDoc, PrivateGardenDocRecord,
    PrivateGardenStore, RelationshipTopologyStore, SelfContinuityStore, SelfModelStore,
    SessionMessage, SessionStore, SessionSummaryStore, TemperamentContinuityStore,
    TurnBlockerLedger, TurnContinuityEvidence, TurnContinuityEvidenceStore, TurnDeliberationClass,
    TurnLedger, TurnLedgerStore, TurnPersonaPressureLevel, WorldSenseStore,
};
use crate::platform::{PlatformHttpClient, ResponseBody};
use crate::tools::{
    build_default_tool_protocol_authority, ToolCatalogAuthority, ToolLlmVisibility,
    ToolProtocolContract,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[test]
fn pre_llm_visibility_window_waits_for_os_outbound_worker_to_exit() {
    assert!(
        !turn_execution::pre_llm_visibility_window_is_settled(0, 0, 1, false, true, true),
        "queue depth alone is not enough; the visibility worker stack must be released before LLM"
    );
    assert!(turn_execution::pre_llm_visibility_window_is_settled(
        0, 0, 0, false, true, false
    ));
    assert!(
        !turn_execution::pre_llm_visibility_window_is_settled(0, 1, 0, true, true, true),
        "active HTTP must still keep the pre-LLM window open"
    );
}

fn synthetic_catalog(entries: &[(&str, ToolLlmVisibility)]) -> Arc<ToolCatalogAuthority> {
    let mut authority = ToolCatalogAuthority::default();
    for (name, visibility) in entries {
        authority.insert(name, *visibility);
    }
    Arc::new(authority)
}

fn test_registry(entries: &[(&str, ToolLlmVisibility)]) -> crate::tools::ToolRegistry {
    test_registry_with_protocols(entries, &[])
}

fn test_registry_with_protocols(
    entries: &[(&str, ToolLlmVisibility)],
    protocols: &[(&str, ToolProtocolContract)],
) -> crate::tools::ToolRegistry {
    let mut protocol_authority = build_default_tool_protocol_authority();
    for (name, contract) in protocols {
        protocol_authority.insert(name, *contract);
    }
    crate::tools::ToolRegistry::new()
        .with_llm_catalog_authority(synthetic_catalog(entries))
        .with_tool_protocol_authority(Arc::new(protocol_authority))
}

#[test]
fn try_send_outbound_waits_for_primary_reply_queue_space() {
    let (bus, _inbound_rx, outbound_rx) = crate::bus::MessageBus::new(1);
    bus.outbound_tx
        .try_send(PcMsg::new("qq_channel", "chat-1", "queued").expect("queued"))
        .expect("fill outbound queue");
    let tx = bus.outbound_tx.clone();
    let receiver = std::thread::spawn(move || {
        let first = outbound_rx.recv().expect("first queued message");
        let second = outbound_rx.recv().expect("primary reply");
        (first.content, second.content)
    });
    let reply = PcMsg::new("qq_channel", "chat-1", "reply").expect("reply");

    assert!(try_send_outbound(&tx, reply, "reply"));

    let (first, second) = receiver.join().expect("receiver joins");
    assert_eq!(first, "queued");
    assert_eq!(second, "reply");
}

#[test]
fn try_send_outbound_waits_for_visibility_queue_space() {
    let (bus, _inbound_rx, outbound_rx) = crate::bus::MessageBus::new(1);
    bus.outbound_tx
        .try_send(PcMsg::new("qq_channel", "chat-1", "queued").expect("queued"))
        .expect("fill outbound queue");
    let tx = bus.outbound_tx.clone();
    let receiver = std::thread::spawn(move || {
        let first = outbound_rx.recv().expect("first queued message");
        let second = outbound_rx.recv().expect("visibility ack");
        (first.content, second.content, second.outbound_kind)
    });
    let mut visibility = PcMsg::new("qq_channel", "chat-1", "ack").expect("visibility");
    visibility.outbound_kind = OutboundKind::Visibility;

    assert!(try_send_outbound(&tx, visibility, "visibility"));

    let (first, second, kind) = receiver.join().expect("receiver joins");
    assert_eq!(first, "queued");
    assert_eq!(second, "ack");
    assert_eq!(kind, OutboundKind::Visibility);
}

#[test]
fn post_reply_payload_defaults_external_content_flag_for_older_jobs() {
    let raw = serde_json::json!({
        "ingress": IngressKind::User,
        "source_channel": "qq_channel",
        "user_content": "hi",
        "reply_content": "hello",
        "tool_calls": 1,
        "now_secs": 42
    })
    .to_string();

    let payload: PostReplyMaintenanceJobPayload =
        serde_json::from_str(&raw).expect("deserialize legacy payload");
    assert!(!payload.external_content_used);
}

#[test]
fn post_reply_maintenance_jobs_adopt_into_detached_work_queue() {
    let store = StubDetachedWorkStore::default();
    let payload = serde_json::json!({
        "ingress": IngressKind::User,
        "source_channel": "qq_channel",
        "user_content": "查看系统状态",
        "reply_content": "正在检查",
        "tool_calls": 0,
        "external_content_used": false,
        "now_secs": 42
    })
    .to_string();
    let msg = PcMsg::new_system(CHANNEL_POST_REPLY_MAINTENANCE, "chat-1", payload)
        .expect("build maintenance message");

    assert!(
        adopt_background_job_as_detached(&store, &msg, "background_job_adopted").expect("adopt")
    );

    let key = crate::agent::DetachedWorkKey::new(
        "qq_channel",
        "chat-1",
        crate::agent::DetachedJobKind::PostReplyMaintenance,
    );
    let stored = store
        .get(&key)
        .expect("load detached work")
        .expect("stored record");
    assert_eq!(stored.state, crate::agent::DetachedWorkState::Pending);

    let (system_inbound_tx, system_inbound_rx, _) = crate::bus::new_system_inbound_channel(4);
    wake_due_detached_background_work(&store, &system_inbound_tx, 1);

    let wake_msg = system_inbound_rx.try_recv().expect("wake enqueued");
    assert_eq!(wake_msg.channel.as_ref(), CHANNEL_DETACHED_WORK_WAKE);
    let wake: crate::agent::DetachedWorkWake =
        serde_json::from_str(&wake_msg.content).expect("decode wake");
    assert_eq!(wake.key, key);
    assert_eq!(
        store
            .get(&key)
            .expect("reload detached work")
            .expect("queued record")
            .state,
        crate::agent::DetachedWorkState::Queued
    );
}

#[test]
fn detached_work_wake_messages_are_lane_background_jobs() {
    let wake = crate::agent::DetachedWorkWake {
        key: crate::agent::DetachedWorkKey::new(
            "qq_channel",
            "chat-1",
            crate::agent::DetachedJobKind::PostReplyMaintenance,
        ),
        revision: 1,
    };
    let msg = PcMsg::new_system(
        CHANNEL_DETACHED_WORK_WAKE,
        "chat-1",
        serde_json::to_string(&wake).expect("serialize wake"),
    )
    .expect("build detached work wake");

    assert!(is_detached_work_wake(&msg));
    assert!(is_lane_background_job(&msg));
    assert_eq!(
        classify_system_work(msg.channel.as_ref(), msg.ingress),
        crate::runtime::system_work::SystemWorkClass::Maintenance
    );
}

#[derive(Default)]
struct DummyPlatformHttp;

impl PlatformHttpClient for DummyPlatformHttp {
    fn get(&mut self, _url: &str, _headers: &[(&str, &str)]) -> Result<(u16, ResponseBody)> {
        Ok((200, ResponseBody::Heap(Vec::new())))
    }

    fn post(
        &mut self,
        _url: &str,
        _headers: &[(&str, &str)],
        _body: &[u8],
    ) -> Result<(u16, ResponseBody)> {
        Ok((200, ResponseBody::Heap(Vec::new())))
    }
}

#[derive(Default)]
struct EmptyMemoryStore;

impl MemoryStore for EmptyMemoryStore {
    fn get_memory(&self) -> Result<String> {
        Ok(String::new())
    }
    fn set_memory(&self, _content: &str) -> Result<()> {
        Ok(())
    }
    fn list_daily_note_names(&self, _recent_n: usize) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
    fn get_daily_note(&self, _name: &str) -> Result<String> {
        Ok(String::new())
    }
    fn write_daily_note(&self, _name: &str, _content: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubSessionStore {
    entries: Mutex<HashMap<String, Vec<SessionMessage>>>,
}

impl SessionStore for StubSessionStore {
    fn append(&self, chat_id: &str, role: &str, content: &str) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(chat_id.to_string())
            .or_default()
            .push(SessionMessage {
                role: role.to_string(),
                content: content.to_string(),
            });
        Ok(())
    }

    fn load_recent(&self, chat_id: &str, n: usize) -> Result<Vec<SessionMessage>> {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let values = entries.get(chat_id).cloned().unwrap_or_default();
        let start = values.len().saturating_sub(n);
        Ok(values[start..].to_vec())
    }

    fn clear(&self, chat_id: &str) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(chat_id);
        Ok(())
    }

    fn list_chat_ids(&self) -> Result<Vec<String>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect())
    }
}

#[derive(Default)]
struct StubSessionSummaryStore;

impl SessionSummaryStore for StubSessionSummaryStore {
    fn get(&self, _chat_id: &str) -> Result<Option<String>> {
        Ok(None)
    }
    fn set(&self, _chat_id: &str, _summary: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubExecutionStateStore {
    entries: Mutex<HashMap<String, ExecutionState>>,
}

impl ExecutionStateStore for StubExecutionStateStore {
    fn get(&self, chat_id: &str) -> Result<Option<ExecutionState>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(chat_id)
            .cloned())
    }
    fn set(&self, chat_id: &str, state: &ExecutionState) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(chat_id.to_string(), state.clone());
        Ok(())
    }
    fn clear(&self, chat_id: &str) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(chat_id);
        Ok(())
    }
}

#[derive(Default)]
struct StubActiveWorkStore {
    entries: Mutex<HashMap<String, crate::agent::ActiveWorkRecord>>,
}

impl crate::agent::ActiveWorkStore for StubActiveWorkStore {
    fn get(&self, chat_id: &str) -> Result<Option<crate::agent::ActiveWorkRecord>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(chat_id)
            .cloned())
    }

    fn set(&self, chat_id: &str, record: &crate::agent::ActiveWorkRecord) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(chat_id.to_string(), record.clone());
        Ok(())
    }

    fn clear(&self, chat_id: &str) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(chat_id);
        Ok(())
    }
}

#[derive(Default)]
struct StubDetachedWorkStore {
    entries: Mutex<HashMap<String, crate::agent::DetachedWorkRecord>>,
}

impl crate::agent::DetachedWorkStore for StubDetachedWorkStore {
    fn get(
        &self,
        key: &crate::agent::DetachedWorkKey,
    ) -> Result<Option<crate::agent::DetachedWorkRecord>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key.storage_key())
            .cloned())
    }

    fn list(&self) -> Result<Vec<crate::agent::DetachedWorkRecord>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect())
    }

    fn upsert(
        &self,
        key: &crate::agent::DetachedWorkKey,
        job: &PcMsg,
        wake_at_ms: u64,
        reason: &str,
    ) -> Result<crate::agent::DetachedWorkUpsertOutcome> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let storage_key = key.storage_key();
        let next = match entries.get(&storage_key) {
            Some(current)
                if current.job == *job
                    && current.wake_at_ms == wake_at_ms
                    && current.last_reason == reason
                    && current.state == crate::agent::DetachedWorkState::Pending =>
            {
                return Ok(crate::agent::DetachedWorkUpsertOutcome {
                    changed: false,
                    record: current.clone(),
                });
            }
            Some(current) => crate::agent::DetachedWorkRecord {
                key: key.clone(),
                job: job.clone(),
                state: crate::agent::DetachedWorkState::Pending,
                wake_at_ms,
                revision: current.revision.saturating_add(1),
                last_reason: reason.to_string(),
                updated_at_ms: 1,
            },
            None => crate::agent::DetachedWorkRecord {
                key: key.clone(),
                job: job.clone(),
                state: crate::agent::DetachedWorkState::Pending,
                wake_at_ms,
                revision: 1,
                last_reason: reason.to_string(),
                updated_at_ms: 1,
            },
        };
        entries.insert(storage_key, next.clone());
        Ok(crate::agent::DetachedWorkUpsertOutcome {
            changed: true,
            record: next,
        })
    }

    fn mark_queued(&self, key: &crate::agent::DetachedWorkKey, revision: u64) -> Result<bool> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let Some(record) = entries.get_mut(&key.storage_key()) else {
            return Ok(false);
        };
        if record.revision != revision || record.state != crate::agent::DetachedWorkState::Pending {
            return Ok(false);
        }
        record.state = crate::agent::DetachedWorkState::Queued;
        Ok(true)
    }

    fn claim_running(
        &self,
        key: &crate::agent::DetachedWorkKey,
        revision: u64,
    ) -> Result<Option<crate::agent::DetachedWorkRecord>> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let Some(record) = entries.get_mut(&key.storage_key()) else {
            return Ok(None);
        };
        if record.revision != revision
            || !matches!(
                record.state,
                crate::agent::DetachedWorkState::Pending | crate::agent::DetachedWorkState::Queued
            )
        {
            return Ok(None);
        }
        record.state = crate::agent::DetachedWorkState::Running;
        Ok(Some(record.clone()))
    }

    fn reschedule(
        &self,
        key: &crate::agent::DetachedWorkKey,
        revision: u64,
        wake_at_ms: u64,
        reason: &str,
    ) -> Result<Option<crate::agent::DetachedWorkRecord>> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let Some(record) = entries.get_mut(&key.storage_key()) else {
            return Ok(None);
        };
        if record.revision != revision {
            return Ok(None);
        }
        record.revision = record.revision.saturating_add(1);
        record.state = crate::agent::DetachedWorkState::Pending;
        record.wake_at_ms = wake_at_ms;
        record.last_reason = reason.to_string();
        Ok(Some(record.clone()))
    }

    fn finish(&self, key: &crate::agent::DetachedWorkKey, revision: u64) -> Result<()> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if entries
            .get(&key.storage_key())
            .is_some_and(|record| record.revision == revision)
        {
            entries.remove(&key.storage_key());
        }
        Ok(())
    }
}

#[derive(Default)]
struct StubSelfModelStore;

impl SelfModelStore for StubSelfModelStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::SelfModel>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _model: &crate::memory::SelfModel) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubSelfAuthoredCoreStore;

impl crate::memory::SelfAuthoredCoreStore for StubSelfAuthoredCoreStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::SelfAuthoredCore>> {
        Ok(None)
    }

    fn set(&self, _scope_id: &str, _core: &crate::memory::SelfAuthoredCore) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubCoreRevisionLedgerStore;

impl crate::memory::CoreRevisionLedgerStore for StubCoreRevisionLedgerStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::CoreRevisionLedger>> {
        Ok(None)
    }

    fn set(&self, _scope_id: &str, _ledger: &crate::memory::CoreRevisionLedger) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

struct StubRelationshipConstitutionStore;

impl crate::memory::RelationshipConstitutionStore for StubRelationshipConstitutionStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::RelationshipConstitution>> {
        Ok(None)
    }

    fn set(
        &self,
        _scope_id: &str,
        _constitution: &crate::memory::RelationshipConstitution,
    ) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct LoadedSelfAuthoredCoreStore {
    value: crate::memory::SelfAuthoredCore,
}

impl crate::memory::SelfAuthoredCoreStore for LoadedSelfAuthoredCoreStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::SelfAuthoredCore>> {
        Ok(Some(self.value.clone()))
    }

    fn set(&self, _scope_id: &str, _core: &crate::memory::SelfAuthoredCore) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct TrackingRelationshipConstitutionStore {
    value: Mutex<Option<crate::memory::RelationshipConstitution>>,
    set_count: AtomicU32,
    clear_count: AtomicU32,
}

impl TrackingRelationshipConstitutionStore {
    fn set_count(&self) -> u32 {
        self.set_count.load(Ordering::Relaxed)
    }

    fn clear_count(&self) -> u32 {
        self.clear_count.load(Ordering::Relaxed)
    }
}

impl crate::memory::RelationshipConstitutionStore for TrackingRelationshipConstitutionStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::RelationshipConstitution>> {
        Ok(self.value.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    fn set(
        &self,
        _scope_id: &str,
        constitution: &crate::memory::RelationshipConstitution,
    ) -> Result<()> {
        *self.value.lock().unwrap_or_else(|e| e.into_inner()) = Some(constitution.clone());
        self.set_count.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        *self.value.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.clear_count.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[derive(Default)]
struct StubWorldSenseStore;

impl WorldSenseStore for StubWorldSenseStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::WorldSense>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _world_sense: &crate::memory::WorldSense) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubAutonomyStrategyStore;

impl AutonomyStrategyStore for StubAutonomyStrategyStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::AutonomyStrategy>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _strategy: &crate::memory::AutonomyStrategy) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubOuterVoiceStore;

impl OuterVoiceStore for StubOuterVoiceStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::OuterVoice>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _outer_voice: &crate::memory::OuterVoice) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubInnerLifeStore;

impl InnerLifeStore for StubInnerLifeStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::InnerLife>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _inner_life: &crate::memory::InnerLife) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

struct LoadedInnerLifeStore {
    value: crate::memory::InnerLife,
}

impl InnerLifeStore for LoadedInnerLifeStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::InnerLife>> {
        Ok(Some(self.value.clone()))
    }

    fn set(&self, _chat_id: &str, _inner_life: &crate::memory::InnerLife) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubSelfContinuityStore;

impl SelfContinuityStore for StubSelfContinuityStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::SelfContinuity>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _continuity: &crate::memory::SelfContinuity) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubFeltSignificanceStore;

impl FeltSignificanceStore for StubFeltSignificanceStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::FeltSignificance>> {
        Ok(None)
    }

    fn set(&self, _scope_id: &str, _significance: &crate::memory::FeltSignificance) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubTemperamentContinuityStore;

impl TemperamentContinuityStore for StubTemperamentContinuityStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::TemperamentContinuity>> {
        Ok(None)
    }

    fn set(
        &self,
        _scope_id: &str,
        _continuity: &crate::memory::TemperamentContinuity,
    ) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubInnerConflictStore;

impl InnerConflictStore for StubInnerConflictStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::InnerConflict>> {
        Ok(None)
    }

    fn set(&self, _scope_id: &str, _conflict: &crate::memory::InnerConflict) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubRelationshipPortfolioStore;

impl crate::memory::RelationshipPortfolioStore for StubRelationshipPortfolioStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::RelationshipPortfolio>> {
        Ok(None)
    }

    fn set(
        &self,
        _scope_id: &str,
        _portfolio: &crate::memory::RelationshipPortfolio,
    ) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubRelationshipTopologyStore;

impl RelationshipTopologyStore for StubRelationshipTopologyStore {
    fn get(&self, _scope_id: &str) -> Result<Option<crate::memory::RelationshipTopology>> {
        Ok(None)
    }

    fn set(&self, _scope_id: &str, _topology: &crate::memory::RelationshipTopology) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _scope_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubPrivateDocStore;

impl PrivateDocStore for StubPrivateDocStore {
    fn get(&self, _chat_id: &str) -> Result<Option<crate::memory::PrivateDocWorkspace>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _workspace: &crate::memory::PrivateDocWorkspace) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubPrivateGardenStore;

impl PrivateGardenStore for StubPrivateGardenStore {
    fn list(&self, _chat_id: &str, _limit: usize) -> Result<Vec<PrivateGardenDocRecord>> {
        Ok(Vec::new())
    }

    fn read(&self, _chat_id: &str, _doc_path: &str) -> Result<Option<PrivateGardenDoc>> {
        Ok(None)
    }

    fn write(
        &self,
        _chat_id: &str,
        _doc_path: &str,
        _content: &str,
        _now_secs: u64,
    ) -> Result<PrivateGardenDocRecord> {
        unreachable!()
    }

    fn delete(&self, _chat_id: &str, _doc_path: &str) -> Result<bool> {
        unreachable!()
    }

    fn move_doc(
        &self,
        _chat_id: &str,
        _from_path: &str,
        _to_path: &str,
        _now_secs: u64,
    ) -> Result<Option<PrivateGardenDocRecord>> {
        unreachable!()
    }
}

#[derive(Default)]
struct StubMentalPrivacyStore;

impl MentalPrivacyStore for StubMentalPrivacyStore {
    fn get(&self, _chat_id: &str) -> Result<Option<MentalPrivacyState>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _state: &MentalPrivacyState) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubRemindAtStore;

impl crate::memory::RemindAtStore for StubRemindAtStore {
    fn get(
        &self,
        _channel: &str,
        _chat_id: &str,
        _id: &str,
    ) -> Result<Option<crate::reminder::ReminderItem>> {
        Ok(None)
    }

    fn upsert(&self, _reminder: &crate::reminder::ReminderItem) -> Result<()> {
        Ok(())
    }

    fn delete(&self, _channel: &str, _chat_id: &str, _id: &str) -> Result<bool> {
        Ok(false)
    }

    fn list_due(
        &self,
        _now_unix_secs: u64,
        _limit: usize,
    ) -> Result<Vec<crate::reminder::ReminderItem>> {
        Ok(Vec::new())
    }

    fn delete_due(&self, _reminder: &crate::reminder::ReminderItem) -> Result<bool> {
        Ok(false)
    }

    fn list_upcoming(
        &self,
        _channel: &str,
        _chat_id: &str,
        _now_unix_secs: u64,
        _limit: usize,
    ) -> Result<Vec<crate::reminder::ReminderItem>> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct StubTaskStore;

impl crate::task::TaskStore for StubTaskStore {
    fn list(
        &self,
        _channel: &str,
        _chat_id: &str,
        _query: crate::task::TaskQuery,
    ) -> Result<Vec<crate::task::TaskItem>> {
        Ok(Vec::new())
    }

    fn get(
        &self,
        _channel: &str,
        _chat_id: &str,
        _id: &str,
    ) -> Result<Option<crate::task::TaskItem>> {
        Ok(None)
    }

    fn upsert(&self, _task: &crate::task::TaskItem) -> Result<()> {
        Ok(())
    }

    fn delete(&self, _channel: &str, _chat_id: &str, _id: &str) -> Result<bool> {
        Ok(false)
    }

    fn list_due_unnotified(
        &self,
        _now_unix_secs: u64,
        _limit: usize,
    ) -> Result<Vec<crate::task::TaskItem>> {
        Ok(Vec::new())
    }

    fn mark_due_notified(
        &self,
        _task: &crate::task::TaskItem,
        _notified_at_unix_secs: u64,
    ) -> Result<bool> {
        Ok(false)
    }
}

#[derive(Default)]
struct StubTaskRunStore {
    entries: Mutex<HashMap<String, crate::task_execution::TaskRunRecord>>,
}

impl crate::task_execution::TaskRunStore for StubTaskRunStore {
    fn get(&self, run_id: &str) -> Result<Option<crate::task_execution::TaskRunRecord>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(run_id)
            .cloned())
    }

    fn upsert(&self, record: &crate::task_execution::TaskRunRecord) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(record.run.run_id.clone(), record.clone());
        Ok(())
    }

    fn list_recent(&self, limit: usize) -> Result<Vec<crate::task_execution::TaskRunRecord>> {
        let mut records = self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect::<Vec<_>>();
        records.sort_by_key(|record| std::cmp::Reverse(record.run.updated_at));
        records.truncate(limit);
        Ok(records)
    }

    fn list_active_for_chat(
        &self,
        channel: &str,
        chat_id: &str,
        limit: usize,
    ) -> Result<Vec<crate::task_execution::TaskRunRecord>> {
        let mut records = self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .filter(|record| {
                record.run.source_channel == channel
                    && record.run.source_chat_id == chat_id
                    && record.run.status.is_active()
            })
            .cloned()
            .collect::<Vec<_>>();
        records.sort_by_key(|record| std::cmp::Reverse(record.run.updated_at));
        records.truncate(limit);
        Ok(records)
    }
}

#[derive(Default)]
struct StubTaskArtifactStore;

impl crate::task_execution::TaskArtifactStore for StubTaskArtifactStore {
    fn put(&self, _record: &crate::task_execution::TaskArtifactRecord) -> Result<()> {
        Ok(())
    }

    fn list_for_run(
        &self,
        _run_id: &str,
        _limit: usize,
    ) -> Result<Vec<crate::task_execution::TaskArtifactRecord>> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct StubTaskExecutionLedgerStore;

impl crate::task_execution::TaskExecutionLedgerStore for StubTaskExecutionLedgerStore {
    fn append(
        &self,
        _run_id: &str,
        _entry: &crate::task_execution::TaskExecutionLedgerEntry,
    ) -> Result<()> {
        Ok(())
    }

    fn list(
        &self,
        _run_id: &str,
        _limit: usize,
    ) -> Result<Vec<crate::task_execution::TaskExecutionLedgerEntry>> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct StubTaskLearningStore;

impl crate::task_execution::TaskLearningStore for StubTaskLearningStore {
    fn get(&self, _learning_id: &str) -> Result<Option<crate::task_execution::TaskLearningRecord>> {
        Ok(None)
    }

    fn upsert(&self, _record: &crate::task_execution::TaskLearningRecord) -> Result<()> {
        Ok(())
    }

    fn list_recent(&self, _limit: usize) -> Result<Vec<crate::task_execution::TaskLearningRecord>> {
        Ok(Vec::new())
    }

    fn list_for_chat(
        &self,
        _channel: &str,
        _chat_id: &str,
        _limit: usize,
    ) -> Result<Vec<crate::task_execution::TaskLearningRecord>> {
        Ok(Vec::new())
    }

    fn list_for_run(
        &self,
        _run_id: &str,
        _limit: usize,
    ) -> Result<Vec<crate::task_execution::TaskLearningRecord>> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct StubLongTermMemoryStore;

impl LongTermMemoryStore for StubLongTermMemoryStore {
    fn upsert_many(&self, _drafts: &[LongTermMemoryDraft], _now_secs: u64) -> Result<usize> {
        Ok(0)
    }
    fn recall(
        &self,
        _query: &str,
        _source_chat_id: Option<&str>,
        _limit: usize,
    ) -> Result<Vec<LongTermMemoryEntry>> {
        Ok(Vec::new())
    }
    fn get(&self, _id: &str) -> Result<Option<LongTermMemoryEntry>> {
        Ok(None)
    }
    fn list(&self, _limit: usize) -> Result<Vec<LongTermMemoryEntry>> {
        Ok(Vec::new())
    }
    fn delete(&self, _id: &str) -> Result<bool> {
        Ok(false)
    }
    fn delete_slot(&self, _slot: &LongTermMemorySlot) -> Result<bool> {
        Ok(false)
    }
    fn count(&self) -> Result<usize> {
        Ok(0)
    }
}

#[derive(Default)]
struct StubContinuityCapsuleStore;

impl crate::memory::ContinuityCapsuleStore for StubContinuityCapsuleStore {
    fn upsert_many(
        &self,
        _drafts: &[crate::memory::ContinuityCapsuleDraft],
        _now_secs: u64,
    ) -> Result<crate::memory::ContinuityCapsuleWriteOutcome> {
        Ok(crate::memory::ContinuityCapsuleWriteOutcome::default())
    }

    fn get(&self, _capsule_id: &str) -> Result<Option<crate::memory::ContinuityCapsule>> {
        Ok(None)
    }

    fn list(&self, _limit: usize) -> Result<Vec<crate::memory::ContinuityCapsule>> {
        Ok(Vec::new())
    }

    fn count(&self) -> Result<usize> {
        Ok(0)
    }
}

#[derive(Default)]
struct StubLongTermMemoryExtractionStateStore;

impl LongTermMemoryExtractionStateStore for StubLongTermMemoryExtractionStateStore {
    fn get(&self, _chat_id: &str) -> Result<Option<LongTermMemoryExtractionState>> {
        Ok(None)
    }
    fn set(&self, _chat_id: &str, _state: &LongTermMemoryExtractionState) -> Result<()> {
        Ok(())
    }
    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubImportantMessageStore;

impl ImportantMessageStore for StubImportantMessageStore {
    fn set_important_offset_from_end(&self, _chat_id: &str, _offset_from_end: u32) -> Result<()> {
        Ok(())
    }
    fn get_important_offset(&self, _chat_id: &str) -> Result<Option<u32>> {
        Ok(None)
    }
    fn clear_important(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct StubPendingRetryStore;

impl PendingRetryStore for StubPendingRetryStore {
    fn save_pending_retry(&self, _msg: &PcMsg) -> Result<()> {
        Ok(())
    }
    fn load_pending_retry(&self) -> Result<Option<PcMsg>> {
        Ok(None)
    }
    fn clear_pending_retry(&self) -> Result<()> {
        Ok(())
    }
}

struct StubTurnLedgerStore;

impl TurnLedgerStore for StubTurnLedgerStore {
    fn get(&self, _chat_id: &str) -> Result<Option<TurnLedger>> {
        Ok(None)
    }

    fn set(&self, _chat_id: &str, _ledger: &TurnLedger) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }
}

struct StubTurnContinuityEvidenceStore;

impl TurnContinuityEvidenceStore for StubTurnContinuityEvidenceStore {
    fn append(&self, _chat_id: &str, _evidence: &TurnContinuityEvidence) -> Result<()> {
        Ok(())
    }

    fn clear(&self, _chat_id: &str) -> Result<()> {
        Ok(())
    }

    fn list_recent(&self, _chat_id: &str, _limit: usize) -> Result<Vec<TurnContinuityEvidence>> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct RecordingTurnLedgerStore {
    entries: Mutex<HashMap<String, TurnLedger>>,
}

impl TurnLedgerStore for RecordingTurnLedgerStore {
    fn get(&self, chat_id: &str) -> Result<Option<TurnLedger>> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(chat_id)
            .cloned())
    }

    fn set(&self, chat_id: &str, ledger: &TurnLedger) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(chat_id.to_string(), ledger.clone());
        Ok(())
    }

    fn clear(&self, chat_id: &str) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(chat_id);
        Ok(())
    }
}

#[derive(Default)]
struct RecordingTurnContinuityEvidenceStore {
    entries: Mutex<HashMap<String, Vec<TurnContinuityEvidence>>>,
}

impl TurnContinuityEvidenceStore for RecordingTurnContinuityEvidenceStore {
    fn append(&self, chat_id: &str, evidence: &TurnContinuityEvidence) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(chat_id.to_string())
            .or_default()
            .push(evidence.clone());
        Ok(())
    }

    fn clear(&self, chat_id: &str) -> Result<()> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(chat_id);
        Ok(())
    }

    fn list_recent(&self, chat_id: &str, limit: usize) -> Result<Vec<TurnContinuityEvidence>> {
        let mut items = self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(chat_id)
            .cloned()
            .unwrap_or_default();
        items.reverse();
        items.truncate(limit);
        Ok(items)
    }
}

struct SequenceStubLlm {
    responses: Mutex<Vec<LlmResponse>>,
}

impl LlmClient for SequenceStubLlm {
    fn model_compat(&self) -> LlmModelCompat {
        LlmModelCompat::default()
    }

    fn chat(
        &self,
        _http: &mut dyn LlmHttpClient,
        _system: &str,
        _messages: &[Message],
        _tools: Option<&[crate::llm::ToolSpec]>,
        _tool_choice: ToolChoicePolicy,
    ) -> Result<LlmResponse> {
        let mut responses = self.responses.lock().unwrap_or_else(|e| e.into_inner());
        if responses.is_empty() {
            return Ok(LlmResponse {
                content: String::new(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            });
        }
        Ok(responses.remove(0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ObservedAgentRequest {
    system: String,
    tool_count: usize,
    tool_choice: ToolChoicePolicy,
    last_message: String,
    message_dump: String,
}

struct ObservedSequenceStubLlm {
    responses: Mutex<Vec<LlmResponse>>,
    observed: Arc<Mutex<Vec<ObservedAgentRequest>>>,
}

impl LlmClient for ObservedSequenceStubLlm {
    fn model_compat(&self) -> LlmModelCompat {
        LlmModelCompat::default()
    }

    fn chat(
        &self,
        _http: &mut dyn LlmHttpClient,
        system: &str,
        messages: &[Message],
        tools: Option<&[crate::llm::ToolSpec]>,
        tool_choice: ToolChoicePolicy,
    ) -> Result<LlmResponse> {
        self.observed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(ObservedAgentRequest {
                system: system.to_string(),
                tool_count: tools.map_or(0, |specs| specs.len()),
                tool_choice,
                last_message: messages
                    .last()
                    .map(|message| message.content.clone())
                    .unwrap_or_default(),
                message_dump: messages
                    .iter()
                    .map(|message| format!("[{}]\n{}", message.role.as_ref(), message.content))
                    .collect::<Vec<_>>()
                    .join("\n---\n"),
            });
        let mut responses = self.responses.lock().unwrap_or_else(|e| e.into_inner());
        if responses.is_empty() {
            return Ok(LlmResponse {
                content: String::new(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            });
        }
        Ok(responses.remove(0))
    }
}

struct StubBoardInfoTool;

impl crate::tools::Tool for StubBoardInfoTool {
    fn name(&self) -> &'static str {
        "board_info"
    }

    fn description(&self) -> &str {
        "return stub board info"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{}}"#
    }

    fn execute(&self, _args: &str, _ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        Ok(serde_json::json!({
            "platform": "linux",
            "hostname": "beetle",
            "pressure_level": "Normal",
            "wifi_sta_connected": true,
            "cpu_model": "Stub CPU",
            "cpu_cores": 4,
            "mem_available_bytes": 268435456u64
        })
        .to_string())
    }
}

struct StubResolvableOfficeMailTool {
    seen_args: Arc<Mutex<Vec<String>>>,
}

impl crate::tools::Tool for StubResolvableOfficeMailTool {
    fn name(&self) -> &'static str {
        "mail"
    }

    fn description(&self) -> &str {
        "return office ambiguity until account_key is resolved"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"op":{"type":"string"},"provider":{"type":"string"},"account_key":{"type":"string"}},"required":["op"]}"#
    }

    fn execute(&self, args: &str, ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        self.execute_outcome(args, ctx)
            .map(|outcome| outcome.content)
    }

    fn execute_outcome(
        &self,
        args: &str,
        _ctx: &mut dyn crate::tools::ToolContext,
    ) -> Result<crate::tools::ToolExecutionOutcome> {
        self.seen_args
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(args.to_string());
        if args.contains(r#""account_key":"mail-work""#) {
            return Ok(crate::tools::ToolExecutionOutcome::text(
                serde_json::json!({
                    "ok": true,
                    "provider": "imap_smtp",
                    "account_key": "mail-work",
                    "messages": [
                        {"id": "msg-1", "subject": "Work mail"}
                    ]
                })
                .to_string(),
            ));
        }
        if args.contains(r#""account_key":"mail-personal""#) {
            return Ok(crate::tools::ToolExecutionOutcome::text(
                serde_json::json!({
                    "ok": true,
                    "provider": "imap_smtp",
                    "account_key": "mail-personal",
                    "messages": [
                        {"id": "msg-2", "subject": "Personal mail"}
                    ]
                })
                .to_string(),
            ));
        }
        Ok(crate::tools::ToolExecutionOutcome::text(
            serde_json::json!({
                "ok": false,
                "provider": "imap_smtp",
                "office_assessment": {
                    "capability": "mail",
                    "resolve_hint": {
                        "status": "ambiguous",
                        "candidate_accounts": [
                            {
                                "account_key": "mail-work",
                                "account_label": "Work",
                                "provider_kind": "imap_smtp",
                                "identity_class": "work"
                            },
                            {
                                "account_key": "mail-personal",
                                "account_label": "Personal",
                                "provider_kind": "imap_smtp",
                                "identity_class": "personal"
                            }
                        ]
                    }
                }
            })
            .to_string(),
        )
        .with_failure_kind(crate::tools::ToolExecutionFailureKind::Capability)
        .with_blocker(crate::tools::ToolExecutionBlocker {
            kind: crate::tools::ToolExecutionBlockerKind::NeedsUserChoice,
            summary: "你要用 Work（mail-work）还是 Personal（mail-personal）这个邮箱账户？"
                .to_string(),
            missing_fields: vec!["account_key".to_string()],
            clarification_fields: vec![crate::tools::ToolClarificationField {
                key: "account_key".to_string(),
                label: "Office account".to_string(),
                description: "Choose which configured account should handle this request."
                    .to_string(),
                required: true,
                secret: false,
                multiple: false,
                options: vec![
                    crate::tools::ToolClarificationOption {
                        value: "mail-work".to_string(),
                        label: "Work（mail-work）".to_string(),
                    },
                    crate::tools::ToolClarificationOption {
                        value: "mail-personal".to_string(),
                        label: "Personal（mail-personal）".to_string(),
                    },
                ],
            }],
        }))
    }
}

struct StubBlockingOfficeConfigTool;

impl crate::tools::Tool for StubBlockingOfficeConfigTool {
    fn name(&self) -> &'static str {
        "office_config"
    }

    fn description(&self) -> &str {
        "return a structured onboarding blocker"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"op":{"type":"string"}},"required":["op"]}"#
    }

    fn execute(&self, args: &str, ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        self.execute_outcome(args, ctx)
            .map(|outcome| outcome.content)
    }

    fn execute_outcome(
        &self,
        _args: &str,
        _ctx: &mut dyn crate::tools::ToolContext,
    ) -> Result<crate::tools::ToolExecutionOutcome> {
        Ok(crate::tools::ToolExecutionOutcome::text(
            serde_json::json!({
                "op": "apply_account",
                "ok": false,
                "payload": {
                    "disposition": "needs_user_facts",
                    "reason": "missing_user_facts",
                    "missing_fields": ["identity_class"],
                }
            })
            .to_string(),
        )
        .with_blocker(crate::tools::ToolExecutionBlocker {
            kind: crate::tools::ToolExecutionBlockerKind::NeedsUserFacts,
            summary: "账户配置被阻塞：identity_class".to_string(),
            missing_fields: vec!["identity_class".to_string()],
            clarification_fields: vec![crate::tools::ToolClarificationField {
                key: "identity_class".to_string(),
                label: "Identity Class".to_string(),
                description: "work|personal|family|shared|other".to_string(),
                required: true,
                secret: false,
                multiple: false,
                options: vec![
                    crate::tools::ToolClarificationOption {
                        value: "work".to_string(),
                        label: "Work".to_string(),
                    },
                    crate::tools::ToolClarificationOption {
                        value: "personal".to_string(),
                        label: "Personal".to_string(),
                    },
                ],
            }],
        }))
    }
}

struct StubChoiceBlockingTool;

impl crate::tools::Tool for StubChoiceBlockingTool {
    fn name(&self) -> &'static str {
        "mail"
    }

    fn description(&self) -> &str {
        "return a structured account choice blocker"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"op":{"type":"string"}},"required":["op"]}"#
    }

    fn execute(&self, args: &str, ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        self.execute_outcome(args, ctx)
            .map(|outcome| outcome.content)
    }

    fn execute_outcome(
        &self,
        _args: &str,
        _ctx: &mut dyn crate::tools::ToolContext,
    ) -> Result<crate::tools::ToolExecutionOutcome> {
        Ok(crate::tools::ToolExecutionOutcome::text(
            serde_json::json!({
                "op": "list",
                "ok": false,
                "payload": {
                    "disposition": "ambiguous",
                    "missing_fields": ["account_key"],
                }
            })
            .to_string(),
        )
        .with_blocker(crate::tools::ToolExecutionBlocker {
            kind: crate::tools::ToolExecutionBlockerKind::NeedsUserChoice,
            summary: "邮件账户选择被阻塞：account_key".to_string(),
            missing_fields: vec!["account_key".to_string()],
            clarification_fields: vec![crate::tools::ToolClarificationField {
                key: "account_key".to_string(),
                label: "Office account".to_string(),
                description: "Choose which account to use.".to_string(),
                required: true,
                secret: false,
                multiple: false,
                options: vec![
                    crate::tools::ToolClarificationOption {
                        value: "mail-work".to_string(),
                        label: "Work mail".to_string(),
                    },
                    crate::tools::ToolClarificationOption {
                        value: "mail-personal".to_string(),
                        label: "Personal mail".to_string(),
                    },
                ],
            }],
        }))
    }
}

struct StubMultiFieldBlockingTool;

impl crate::tools::Tool for StubMultiFieldBlockingTool {
    fn name(&self) -> &'static str {
        "office_config"
    }

    fn description(&self) -> &str {
        "return a structured multi-field onboarding blocker"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"op":{"type":"string"}},"required":["op"]}"#
    }

    fn execute(&self, args: &str, ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        self.execute_outcome(args, ctx)
            .map(|outcome| outcome.content)
    }

    fn execute_outcome(
        &self,
        _args: &str,
        _ctx: &mut dyn crate::tools::ToolContext,
    ) -> Result<crate::tools::ToolExecutionOutcome> {
        Ok(crate::tools::ToolExecutionOutcome::text(
            serde_json::json!({
                "op": "apply_account",
                "ok": false,
                "payload": {
                    "disposition": "needs_user_facts",
                    "reason": "missing_user_facts",
                    "missing_fields": ["identity_class", "mail_imap_host"],
                }
            })
            .to_string(),
        )
        .with_blocker(crate::tools::ToolExecutionBlocker {
            kind: crate::tools::ToolExecutionBlockerKind::NeedsUserFacts,
            summary: "账户配置被阻塞：identity_class, mail_imap_host".to_string(),
            missing_fields: vec!["identity_class".to_string(), "mail_imap_host".to_string()],
            clarification_fields: vec![
                crate::tools::ToolClarificationField {
                    key: "identity_class".to_string(),
                    label: "Identity Class".to_string(),
                    description: "work|personal|family|shared|other".to_string(),
                    required: true,
                    secret: false,
                    multiple: false,
                    options: vec![
                        crate::tools::ToolClarificationOption {
                            value: "work".to_string(),
                            label: "Work".to_string(),
                        },
                        crate::tools::ToolClarificationOption {
                            value: "personal".to_string(),
                            label: "Personal".to_string(),
                        },
                    ],
                },
                crate::tools::ToolClarificationField {
                    key: "mail_imap_host".to_string(),
                    label: "IMAP host".to_string(),
                    description: "The IMAP server host.".to_string(),
                    required: true,
                    secret: false,
                    multiple: false,
                    options: vec![],
                },
            ],
        }))
    }
}

struct StubCapabilityBoundTool;

impl crate::tools::Tool for StubCapabilityBoundTool {
    fn name(&self) -> &'static str {
        "network_probe"
    }

    fn description(&self) -> &str {
        "should be blocked by runtime capability before execution"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{}}"#
    }

    fn execute(&self, _args: &str, _ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        panic!("runtime capability blocked tool should not execute")
    }

    fn capability_contract(&self) -> crate::tools::ToolCapabilityContract {
        crate::tools::ToolCapabilityContract::required(&[
            crate::orchestrator::RUNTIME_CAPABILITY_NETWORK_OUTBOUND_HTTP,
        ])
    }
}

struct StubMemorySearchTool;

impl crate::tools::Tool for StubMemorySearchTool {
    fn name(&self) -> &'static str {
        "memory_search"
    }

    fn description(&self) -> &str {
        "search stub memory"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}"#
    }

    fn execute(&self, _args: &str, _ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        Ok(r#"{"matches":[]}"#.to_string())
    }
}

struct StubArgumentCaptureTool {
    observed_args: Arc<Mutex<Vec<String>>>,
}

impl crate::tools::Tool for StubArgumentCaptureTool {
    fn name(&self) -> &'static str {
        "argument_capture"
    }

    fn description(&self) -> &str {
        "capture tool arguments"
    }

    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"op":{"type":"string"},"kind":{"type":"string"},"topic":{"type":"string"}},"required":["op"]}"#
    }

    fn execute(&self, args: &str, _ctx: &mut dyn crate::tools::ToolContext) -> Result<String> {
        self.observed_args
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(args.to_string());
        Ok(r#"{"ok":true}"#.to_string())
    }
}

struct RuntimeCapabilitiesRestoreGuard {
    snapshot: Vec<crate::orchestrator::RuntimeCapabilityState>,
}

impl Drop for RuntimeCapabilitiesRestoreGuard {
    fn drop(&mut self) {
        for state in self.snapshot.drain(..) {
            crate::orchestrator::update_runtime_capability(
                crate::orchestrator::RuntimeCapabilityUpdate {
                    id: state.id,
                    status: state.status,
                    reason: state.reason,
                    observed_at_secs: state.observed_at_secs.max(1),
                    recovery_hint: state.recovery_hint,
                },
            );
        }
    }
}

fn with_runtime_capabilities_restored<T>(f: impl FnOnce() -> T) -> T {
    let _guard = crate::orchestrator::runtime_capability::RUNTIME_CAPABILITY_TEST_MUTEX
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _restore = RuntimeCapabilitiesRestoreGuard {
        snapshot: crate::orchestrator::runtime_capability_snapshot(),
    };
    f()
}

fn test_agent_loop_config() -> AgentLoopConfig {
    let mut config = crate::AppConfig::load_from_env();
    config.enabled_channel = crate::CHANNEL_QQ_CHANNEL.to_string();
    config.qq_channel_app_id = "qq-app".to_string();
    config.qq_channel_secret = "qq-secret".to_string();
    let platform: Arc<dyn crate::Platform> = Arc::new(crate::platform::LinuxPlatform::new());
    AgentLoopConfig {
        runtime: crate::RuntimeServices {
            config_store: platform.config_store(),
            memory_system_kind: crate::memory::MemorySystemKind::EspCompact,
            skill_storage: platform.skill_storage(),
            skill_meta_store: platform.skill_meta_store(),
            memory_store: Arc::new(EmptyMemoryStore),
            long_term_memory_store: Arc::new(StubLongTermMemoryStore),
            continuity_capsule_store: Arc::new(StubContinuityCapsuleStore),
            long_term_memory_extraction_state_store: Arc::new(
                StubLongTermMemoryExtractionStateStore,
            ),
            session_store: Arc::new(StubSessionStore::default()),
            pending_retry_store: Arc::new(StubPendingRetryStore),
            calendar_store: platform.calendar_store(),
            #[cfg(feature = "capability_office")]
            office_credential_store: platform.office_credential_store(),
            #[cfg(feature = "capability_office")]
            office_runtime_status_store: platform.office_runtime_status_store(),
            task_store: Arc::new(StubTaskStore),
            task_run_store: Arc::new(StubTaskRunStore::default()),
            task_artifact_store: Arc::new(StubTaskArtifactStore),
            task_execution_ledger_store: Arc::new(StubTaskExecutionLedgerStore),
            task_learning_store: Arc::new(StubTaskLearningStore),
            active_work_store: Arc::new(StubActiveWorkStore::default()),
            detached_work_store: Arc::new(StubDetachedWorkStore::default()),
            execution_state_store: Arc::new(StubExecutionStateStore::default()),
            self_model_store: Arc::new(StubSelfModelStore),
            self_authored_core_store: Arc::new(StubSelfAuthoredCoreStore),
            core_revision_ledger_store: Arc::new(StubCoreRevisionLedgerStore),
            relationship_constitution_store: Arc::new(StubRelationshipConstitutionStore),
            relationship_portfolio_store: Arc::new(StubRelationshipPortfolioStore),
            world_sense_store: Arc::new(StubWorldSenseStore),
            autonomy_strategy_store: Arc::new(StubAutonomyStrategyStore),
            outer_voice_store: Arc::new(StubOuterVoiceStore),
            inner_life_store: Arc::new(StubInnerLifeStore),
            self_continuity_store: Arc::new(StubSelfContinuityStore),
            felt_significance_store: Arc::new(StubFeltSignificanceStore),
            temperament_continuity_store: Arc::new(StubTemperamentContinuityStore),
            inner_conflict_store: Arc::new(StubInnerConflictStore),
            relationship_topology_store: Arc::new(StubRelationshipTopologyStore),
            private_doc_store: Arc::new(StubPrivateDocStore),
            private_garden_store: Arc::new(StubPrivateGardenStore),
            mental_privacy_store: Arc::new(StubMentalPrivacyStore),
            important_message_store: Arc::new(StubImportantMessageStore),
            remind_at_store: Arc::new(StubRemindAtStore),
            session_summary_store: Arc::new(StubSessionSummaryStore),
            turn_continuity_evidence_store: Arc::new(StubTurnContinuityEvidenceStore),
            turn_ledger_store: Arc::new(StubTurnLedgerStore),
            emotion_signal_store: Arc::new(crate::memory::MemoryEmotionSignalStore::new()),
            platform,
        },
        get_skill_descriptions: Arc::new(String::new),
        tg_group_activation: Arc::from(""),
        channel_capability_registry: Arc::new(crate::build_channel_capability_registry(
            &config, false,
        )),
        strategy: AgentRunStrategy::Embedded,
        stream_editor: None,
        stream_editor_channel: None,
        chat_streams: Arc::new(crate::chat_stream::ChatStreamBroker::new()),
        resolve_locale: Arc::new(|| UiLocale::Zh),
    }
}

#[test]
fn agent_loop_config_exposes_shared_runtime_services() {
    let mut config = test_agent_loop_config();
    let session_store = Arc::new(StubSessionStore::default());
    config.runtime.session_store =
        Arc::clone(&session_store) as Arc<dyn SessionStore + Send + Sync>;

    assert!(Arc::ptr_eq(
        &config.runtime.session_store,
        &(session_store as Arc<dyn SessionStore + Send + Sync>)
    ));
}

#[derive(Clone)]
enum BenchmarkRegistryMode {
    Empty,
    MessagePrimary,
}

#[derive(Clone)]
struct AgentTurnBenchmarkCase {
    name: &'static str,
    msg: PcMsg,
    registry_mode: BenchmarkRegistryMode,
    strategy: AgentRunStrategy,
    responses: Vec<LlmResponse>,
    expected_llm_calls: usize,
    expected_react_rounds: u32,
    expected_tool_calls: u32,
    expected_streamed: bool,
    expected_current_primary_delivered: bool,
    expected_outcome_fragment: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AgentTurnBenchmarkResult {
    case_name: &'static str,
    llm_calls: usize,
    react_rounds: u32,
    tool_calls: u32,
    streamed: bool,
    current_primary_delivered: bool,
    outcome_fragment_present: bool,
    passed: bool,
}

fn build_benchmark_registry(mode: &BenchmarkRegistryMode) -> crate::tools::ToolRegistry {
    let mut registry = test_registry(&[("message", ToolLlmVisibility::user_only())]);
    if matches!(mode, BenchmarkRegistryMode::MessagePrimary) {
        registry.register(Box::new(crate::tools::MessageTool));
    }
    registry
}

fn run_agent_turn_benchmark_case(case: AgentTurnBenchmarkCase) -> AgentTurnBenchmarkResult {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(case.responses),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = build_benchmark_registry(&case.registry_mode);
    let mut config = test_agent_loop_config();
    config.strategy = case.strategy;
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn { outcome, telemetry } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &case.msg,
        &outbound_tx,
        "bench-req",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("benchmark execute turn");
    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    let WorkerOutcome::Content(outcome_text) = outcome;
    let llm_calls = observed.len();
    let outcome_fragment_present = outcome_text.contains(case.expected_outcome_fragment);
    let passed = llm_calls == case.expected_llm_calls
        && telemetry.latency.react_rounds == case.expected_react_rounds
        && telemetry.latency.tool_calls == case.expected_tool_calls
        && telemetry.streamed == case.expected_streamed
        && telemetry.delivery.current_primary_delivered == case.expected_current_primary_delivered
        && outcome_fragment_present;
    AgentTurnBenchmarkResult {
        case_name: case.name,
        llm_calls,
        react_rounds: telemetry.latency.react_rounds,
        tool_calls: telemetry.latency.tool_calls,
        streamed: telemetry.streamed,
        current_primary_delivered: telemetry.delivery.current_primary_delivered,
        outcome_fragment_present,
        passed,
    }
}

#[test]
fn summarize_tool_results_keeps_multiline_preview() {
    let input = concat!(
        "Tool results:\n",
        "[call_1]: Beijing weather: sunny\n",
        "Temperature 25C\n",
        "Humidity 20%\n"
    );
    let summary = summarize_tool_results(input);
    assert!(summary.contains("Beijing weather: sunny"));
    assert!(summary.contains("Temperature 25C"));
}

#[test]
fn summarize_tool_results_adds_total_bytes_for_long_output() {
    let long_value = "a".repeat(120);
    let input = format!("Tool results:\n[call_1]: {}", long_value);
    let summary = summarize_tool_results(&input);
    assert!(summary.contains("[120 bytes total]"));
    assert!(summary.contains("[call_1]: aaaa"));
}

#[test]
fn summarize_tool_results_keeps_tail_for_long_legacy_output() {
    let input =
        "Tool results:\n[call_1]: prefix text ".to_string() + &"x".repeat(120) + " tail-marker-404";
    let summary = summarize_tool_results(&input);
    assert!(summary.contains("prefix text"));
    assert!(summary.contains("tail-marker-404"));
    assert!(summary.contains(" ... "));
}

#[test]
fn summarize_tool_results_understands_structured_tool_result_blocks() {
    let input = concat!(
        "Tool results:\n",
        "<tool_result id=\"call_1\" tool=\"web_search\" status=\"error\" failure=\"permanent\" repeat_count=\"2\">\n",
        "[tool error] Resource not found.\n",
        "</tool_result>\n",
    );
    let summary = summarize_tool_results(input);
    assert!(summary.contains("[call_1] web_search status=error failure=permanent repeat=2"));
    assert!(summary.contains("Resource not found"));
}

#[test]
fn summarize_tool_results_keeps_tail_for_long_structured_blocks() {
    let input = concat!(
        "Tool results:\n",
        "<tool_result id=\"call_1\" tool=\"read_file\" status=\"ok\">\n",
        "head section ",
        "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx ",
        "tail-path=/tmp/final.log\n",
        "</tool_result>\n",
    );
    let summary = summarize_tool_results(input);
    assert!(summary.contains("head section"));
    assert!(summary.contains("tail-path=/tmp/final.log"));
    assert!(summary.contains(" ... "));
}

#[test]
fn summarize_tool_results_drops_round_guidance_block() {
    let input = concat!(
        "Tool results:\n",
        "<tool_round_guidance>\n",
        "[SYSTEM] Explain the blocker clearly.\n",
        "</tool_round_guidance>\n",
    );
    let summary = summarize_tool_results(input);
    assert!(!summary.contains("[guidance]"));
    assert!(!summary.contains("Explain the blocker clearly"));
}

#[test]
fn summarize_tool_results_keeps_tool_evidence_summary() {
    let input = concat!(
        "Tool results:\n",
        "<surface_evidence surface=\"public_runtime\" authority=\"public_runtime_host\">\n",
        "- [call_1] read_file: version = 1.2.3\n",
        "- [call_2] web_search: release date 2026-03-31\n",
        "</surface_evidence>\n",
    );
    let summary = summarize_tool_results(input);
    assert!(summary.contains("[evidence] - [call_1] read_file: version = 1.2.3"));
    assert!(summary.contains("[evidence] - [call_2] web_search: release date 2026-03-31"));
    assert!(summary.contains("[surface=public_runtime authority=public_runtime_host]"));
}

#[test]
fn summarize_tool_results_keeps_memory_grounding_summary() {
    let input = concat!(
        "Tool results:\n",
        "<memory_grounding>\n",
        "[summary] 用户偏好直接回答\n",
        "[long_term] - [project:current_project] 继续收口长期记忆\n",
        "</memory_grounding>\n",
    );
    let summary = summarize_tool_results(input);
    assert!(summary.contains("[memory]"));
    assert!(summary.contains("用户偏好直接回答"));
    assert!(summary.contains("current_project"));
}

#[test]
fn summarize_tool_results_keeps_structured_blocks_together() {
    let input = concat!(
        "Tool results:\n",
        "<tool_result id=\"call_1\" tool=\"read_file\" status=\"ok\">\n",
        "version = 1.2.3\n",
        "</tool_result>\n",
        "<surface_evidence surface=\"public_runtime\" authority=\"public_runtime_host\">\n",
        "- [call_1] read_file: version = 1.2.3\n",
        "</surface_evidence>\n",
        "<memory_grounding>\n",
        "[summary] 用户偏好直接回答\n",
        "[long_term] - [project:current_project] 继续收口长期记忆\n",
        "</memory_grounding>\n",
    );
    let summary = summarize_tool_results(input);
    assert!(summary.contains("[call_1] read_file status=ok: version = 1.2.3"));
    assert!(summary.contains("[evidence] - [call_1] read_file: version = 1.2.3"));
    assert!(summary.contains("[memory] [summary] 用户偏好直接回答"));
}

#[test]
fn render_surface_evidence_block_includes_surface_and_authority() {
    let block = render_surface_evidence_block(
        ReplySurface::PublicRuntime,
        &[String::from("- [call_1] board_info: cpu_usage=12%")],
        0,
    );
    assert!(block.contains(
        "<surface_evidence surface=\"public_runtime\" authority=\"public_runtime_host\">"
    ));
    assert!(block.contains("board_info: cpu_usage=12%"));
    assert!(block.contains("</surface_evidence>"));
}

#[test]
fn assemble_tool_round_user_message_reserves_space_for_evidence_before_memory() {
    let raw = format!(
        "Tool results:\n<tool_result id=\"call_1\" tool=\"read_file\" status=\"ok\">\n{}\n</tool_result>",
        "x".repeat(4300)
    );
    let evidence = render_surface_evidence_block(
        ReplySurface::PublicRuntime,
        &[String::from(
            "- [call_1] read_file: version=1.2.3 path=/tmp/build.log",
        )],
        0,
    );

    let (assembled, truncated) = assemble_tool_round_user_message(
        raw.as_str(),
        false,
        Some(evidence.as_str()),
        None,
        MAX_TOOL_RESULTS_USER_MESSAGE_LEN,
    );

    assert!(truncated);
    assert!(assembled.contains("<surface_evidence surface=\"public_runtime\""));
    assert!(assembled.contains("version=1.2.3"));
}

#[test]
fn assemble_tool_round_user_message_shrinks_memory_before_evidence() {
    let raw = format!(
        "Tool results:\n<tool_result id=\"call_1\" tool=\"read_file\" status=\"ok\">\n{}\n</tool_result>",
        "y".repeat(4200)
    );
    let evidence = render_surface_evidence_block(
        ReplySurface::PublicRuntime,
        &[String::from(
            "- [call_1] read_file: keep-this-evidence=/tmp/config.toml",
        )],
        0,
    );
    let memory = render_memory_grounding_block(&format!(
        "[summary] 用户偏好直接回答 {}\n[long_term] - [project:current_project] {}",
        "m".repeat(700),
        "keep memory low ".repeat(18)
    ));

    let (assembled, truncated) = assemble_tool_round_user_message(
        raw.as_str(),
        false,
        Some(evidence.as_str()),
        Some(memory.as_str()),
        MAX_TOOL_RESULTS_USER_MESSAGE_LEN,
    );

    assert!(truncated);
    assert!(assembled.contains("keep-this-evidence=/tmp/config.toml"));
}

#[test]
fn build_memory_grounding_text_keeps_summary_and_long_term_bullets() {
    let grounding = build_memory_grounding_text(
        Some("用户喜欢直接、技术化的回答。"),
        Some(
            "## Long-term memory\n### Active context\n- [project:current_project] 继续收口长期记忆\n### User profile\n- [preference:response_style] 喜欢直接回答",
        ),
    )
    .expect("grounding");
    assert!(grounding.contains("[summary]"));
    assert!(grounding.contains("[long_term]"));
    assert!(grounding.contains("current_project"));
    assert!(grounding.contains("response_style"));
}

#[test]
fn tool_evidence_preview_keeps_head_and_tail_for_long_results() {
    let preview = build_tool_evidence_preview(
        "first line has the important context and then a lot of filler text keeps going for quite a while across this synthetic long sample so the preview must shrink the middle and still preserve the tail-marker-XYZ",
    )
    .expect("preview");
    assert!(preview.contains("first line"));
    assert!(preview.contains("tail-marker-XYZ"));
    assert!(preview.contains(" ... "));
}

#[test]
fn compact_early_tool_rounds_keeps_assistant_tail_context() {
    let mut messages = vec![
        Message {
            role: Cow::Borrowed("user"),
            content: "latest request".to_string(),
        },
        Message {
            role: Cow::Borrowed("assistant"),
            content: "head analysis ".to_string()
                + &"x".repeat(220)
                + " final decision: use file /tmp/result.json",
        },
        Message {
            role: Cow::Borrowed("assistant"),
            content: "recent assistant".to_string(),
        },
        Message {
            role: Cow::Borrowed("user"),
            content: "recent user followup".to_string(),
        },
        Message {
            role: Cow::Borrowed("assistant"),
            content: "latest assistant".to_string(),
        },
        Message {
            role: Cow::Borrowed("user"),
            content: "latest tool results".to_string(),
        },
    ];
    compact_early_tool_rounds(&mut messages, 1);
    assert!(messages[1].content.contains("head analysis"));
    assert!(messages[1]
        .content
        .contains("final decision: use file /tmp/result.json"));
    assert!(messages[1].content.contains("[compressed]"));
    assert!(messages[1].content.contains(" ... "));
}

#[test]
fn compact_early_tool_rounds_leaves_recent_assistant_messages_intact() {
    let original = "recent assistant should stay whole".to_string();
    let mut messages = vec![
        Message {
            role: Cow::Borrowed("user"),
            content: "latest request".to_string(),
        },
        Message {
            role: Cow::Borrowed("assistant"),
            content: "older assistant ".to_string() + &"y".repeat(220),
        },
        Message {
            role: Cow::Borrowed("assistant"),
            content: original.clone(),
        },
        Message {
            role: Cow::Borrowed("user"),
            content: "recent user followup".to_string(),
        },
        Message {
            role: Cow::Borrowed("assistant"),
            content: "latest assistant".to_string(),
        },
        Message {
            role: Cow::Borrowed("user"),
            content: "latest tool results".to_string(),
        },
    ];
    compact_early_tool_rounds(&mut messages, 1);
    assert_eq!(messages[2].content, original);
}

#[test]
fn execute_turn_keeps_canonical_reply_when_message_tool_targets_current_chat_explicitly() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "message".to_string(),
                    input: r#"{"content":"工具主答复","channel":"qq_channel","chat_id":"chat-1","delivery_kind":"primary"}"#.to_string(),
                }]),
            },
            LlmResponse {
                content: "规范主回复".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("message", ToolLlmVisibility::user_only())]);
    registry.register(Box::new(crate::tools::MessageTool));
    let config = test_agent_loop_config();
    let msg = PcMsg::new_inbound("qq_channel", "chat-1", "测试多轮发送", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn { outcome, telemetry } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-1",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    assert!(matches!(outcome, WorkerOutcome::Content(ref text) if text == "规范主回复"));
    assert!(!telemetry.streamed);
    assert!(!telemetry.delivery.current_primary_delivered);
    assert_eq!(telemetry.delivery.tool_outbound_suppressed, 0);
    let ack = outbound_rx.try_recv().expect("pre-LLM visibility ack");
    assert_eq!(ack.content, "已收到，正在处理");
    assert_eq!(ack.outbound_kind, crate::bus::OutboundKind::Visibility);
    let milestone = outbound_rx
        .try_recv()
        .expect("first tool visibility milestone");
    assert_eq!(milestone.content, "已进入首个工具执行");
    assert_eq!(
        milestone.outbound_kind,
        crate::bus::OutboundKind::Visibility
    );
    assert!(outbound_rx.try_recv().is_err());
}

#[test]
fn esp_compact_first_turn_skips_sync_disclosure_adjudication_even_with_private_material() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "正常主回复".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: r#"{"boundary_touch":false,"request_kind":"none","touched_targets":[],"share_action":"explain_without_quote","response_mode":"direct_answer","acknowledge_boundary":false,"relational_frame":"","boundary_explanation_style":"","repair_signal":"","disclosure_risk_note":"","response_guidance":"","rationale":"","boundary_persona_update":null,"relational_state_update":null}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: r#"{"stance_summary":"steady","priority_order":["self_authored_core","boundary","user_contract","relationship","task","resources"],"response_mode":"steady_task","task_scope":"full","initiative_posture":"answer_directly","relationship_posture":"steady","resource_posture":"compact","response_guidance":"answer directly","rationale":"test"}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = crate::tools::ToolRegistry::new();
    let mut config = test_agent_loop_config();
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "这是存在中的内在余波。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-1", "你现在在想什么？", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn {
        outcome,
        telemetry: _telemetry,
    } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-esp-compact",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    assert!(matches!(outcome, WorkerOutcome::Content(ref text) if text == "正常主回复"));
    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(
        observed.len(),
        1,
        "esp compact first turn should only issue the main reply llm call"
    );
    assert_eq!(observed[0].tool_count, 0);
    assert!(!observed[0]
        .system
        .contains("pre-disclosure privacy adjudicator"));
    assert!(!observed[0]
        .system
        .contains("current-turn persona priority before the main reply is written"));
    let output_contract_start = observed[0]
        .system
        .rfind("## Output Contract")
        .expect("final LLM prompt must include output contract");
    let output_contract = &observed[0].system[output_contract_start..];
    assert!(
        output_contract.contains("heading and its body on the same line"),
        "{output_contract}"
    );
    assert!(
        observed[0]
            .system
            .trim_end()
            .ends_with("current chat channel: qq_channel."),
        "{}",
        observed[0].system
    );
}

#[test]
fn esp_compact_prepare_runtime_keeps_embedded_first_turn_plan() {
    let config = test_agent_loop_config();
    let msg = PcMsg::new_inbound("qq_channel", "chat-1", "你好", false).expect("message");
    let registry = crate::tools::ToolRegistry::new();
    let _llm = SequenceStubLlm {
        responses: Mutex::new(Vec::new()),
    };
    let has_tools = !registry
        .tool_specs_for_llm(&crate::tools::ToolPolicyContext::new(
            msg.ingress,
            msg.channel.as_ref(),
        ))
        .is_empty();

    let mut session = Box::new(self::worker_context_stages::WorkerPrepareSession::new(
        Instant::now(),
    ));
    self::worker_context_stages::compute_prepare_runtime(&mut session, &msg, &config, has_tools);
    let runtime_stage = session.runtime_stage().expect("runtime stage");
    assert_eq!(
        runtime_stage.participation_plan,
        crate::memory::PromptParticipationPlan::embedded_first_turn_default()
    );
    assert!(!runtime_stage.has_tools);
}

#[test]
fn linux_full_first_turn_keeps_sync_disclosure_adjudication_when_private_material_exists() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: r#"{"boundary_touch":false,"request_kind":"none","touched_targets":[],"share_action":"explain_without_quote","response_mode":"direct_answer","acknowledge_boundary":false,"relational_frame":"","boundary_explanation_style":"","repair_signal":"","disclosure_risk_note":"","response_guidance":"","rationale":"","boundary_persona_update":null,"relational_state_update":null}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: r#"{"stance_summary":"steady","priority_order":["self_authored_core","boundary","user_contract","relationship","task","resources"],"response_mode":"steady_task","task_scope":"full","initiative_posture":"answer_directly","relationship_posture":"steady","resource_posture":"full","response_guidance":"answer directly","rationale":"test"}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: "Linux 主回复".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = crate::tools::ToolRegistry::new();
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "这是存在中的内在余波。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-1", "你现在在想什么？", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn {
        outcome: _outcome,
        telemetry: _telemetry,
    } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-linux-full",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        observed.len() >= 2,
        "linux full should retain synchronous governance calls before the main reply"
    );
    assert!(observed.iter().any(|request| request
        .system
        .contains("pre-disclosure privacy adjudicator")));
}

#[test]
fn linux_full_public_ops_request_still_runs_sync_disclosure_adjudication() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: r#"{"boundary_touch":false,"request_kind":"none","touched_targets":[],"share_action":"allow_original","response_mode":"direct_answer","acknowledge_boundary":false,"relational_frame":"","boundary_explanation_style":"","repair_signal":"","disclosure_risk_note":"","response_guidance":"","rationale":"","boundary_persona_update":null,"relational_state_update":null}"#.to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let registry = crate::tools::ToolRegistry::new();
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "这是存在中的内在余波。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg = PcMsg::new_inbound("qq_channel", "chat-ops", "查看系统状态", false).expect("message");
    let has_tools = !registry
        .tool_specs_for_llm(&crate::tools::ToolPolicyContext::new(
            msg.ingress,
            msg.channel.as_ref(),
        ))
        .is_empty();

    let mut session = Box::new(self::worker_context_stages::WorkerPrepareSession::new(
        Instant::now(),
    ));
    self::worker_context_stages::compute_prepare_runtime(&mut session, &msg, &config, has_tools);
    let mut tool_ctx = HttpClientToolContext {
        http: &mut http,
        chat_id: Some(msg.chat_id.clone()),
        ingress: msg.ingress,
        channel: Some(msg.channel.clone()),
        tool_registry: None,
        channel_capability_registry: Arc::clone(&config.channel_capability_registry),
        supports_current_chat_outbound_message: false,
        supports_explicit_outbound_message: false,
        outbound_message_budget: 0,
        outbound_message_count: 0,
        locale: UiLocale::Zh,
    };

    self::worker_context_stages::run_prepare_mental_privacy(
        &mut session,
        &llm,
        &msg,
        &config,
        &mut tool_ctx,
    );

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        observed.iter().any(|request| request
            .system
            .contains("pre-disclosure privacy adjudicator")),
        "private DM turns should still run disclosure adjudication before the main reply"
    );
}

#[test]
fn esp_compact_first_turn_does_not_sync_relationship_constitution_store() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "ESP 主回复".to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = crate::tools::ToolRegistry::new();
    let mut config = test_agent_loop_config();
    config.runtime.self_authored_core_store = Arc::new(LoadedSelfAuthoredCoreStore {
        value: crate::memory::SelfAuthoredCore {
            identity_anchor: "board beetle".to_string(),
            default_response_mode: "steady_task".to_string(),
            default_task_scope: "full".to_string(),
            default_initiative_posture: "answer_directly".to_string(),
            default_relationship_posture: "steady".to_string(),
            updated_at: 1,
            ..crate::memory::SelfAuthoredCore::default()
        },
    });
    let tracked_store = Arc::new(TrackingRelationshipConstitutionStore::default());
    config.runtime.relationship_constitution_store = tracked_store.clone();
    let msg = PcMsg::new_inbound("qq_channel", "chat-1", "继续回答", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn {
        outcome,
        telemetry: _telemetry,
    } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-esp-no-sync-constitution",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    assert!(matches!(
        outcome,
        WorkerOutcome::Content(ref text)
            if text == "ESP 主回复"
    ));
    assert_eq!(
        tracked_store.set_count(),
        0,
        "esp compact first turn must not sync relationship constitution on the hot path"
    );
    assert_eq!(tracked_store.clear_count(), 0);
}

#[test]
fn linux_full_first_turn_keeps_sync_relationship_constitution_store() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: r#"{"boundary_touch":false,"request_kind":"none","touched_targets":[],"share_action":"explain_without_quote","response_mode":"direct_answer","acknowledge_boundary":false,"relational_frame":"","boundary_explanation_style":"","repair_signal":"","disclosure_risk_note":"","response_guidance":"","rationale":"","boundary_persona_update":null,"relational_state_update":null}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: r#"{"stance_summary":"steady","priority_order":["self_authored_core","boundary","user_contract","relationship","task","resources"],"response_mode":"steady_task","task_scope":"full","initiative_posture":"answer_directly","relationship_posture":"steady","resource_posture":"full","response_guidance":"answer directly","rationale":"test"}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: "Linux 主回复".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = crate::tools::ToolRegistry::new();
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.self_authored_core_store = Arc::new(LoadedSelfAuthoredCoreStore {
        value: crate::memory::SelfAuthoredCore {
            identity_anchor: "board beetle".to_string(),
            default_response_mode: "steady_task".to_string(),
            default_task_scope: "full".to_string(),
            default_initiative_posture: "answer_directly".to_string(),
            default_relationship_posture: "steady".to_string(),
            updated_at: 1,
            ..crate::memory::SelfAuthoredCore::default()
        },
    });
    let tracked_store = Arc::new(TrackingRelationshipConstitutionStore::default());
    config.runtime.relationship_constitution_store = tracked_store.clone();
    let msg = PcMsg::new_inbound("qq_channel", "chat-1", "继续回答", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn {
        outcome: _outcome,
        telemetry: _telemetry,
    } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-linux-sync-constitution",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    assert!(
        tracked_store.set_count() > 0,
        "linux full should keep syncing relationship constitution on the hot path"
    );
    assert_eq!(tracked_store.clear_count(), 0);
}

#[test]
fn finalize_turn_skips_mental_privacy_review_for_public_ops_reply() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: r#"{"applies":true,"request_kind":"share_any","share_action":"refuse","response":"系统信息属于内部运行机制，不对外公开。","rationale":"bad rewrite","touched_targets":["inner_life"]}"#.to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "这是存在中的内在余波。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg = PcMsg::new_inbound("qq_channel", "chat-ops", "查看系统信息", false).expect("message");
    let reply = "系统状态正常，CPU 12%，内存可用 128MB。".to_string();
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: true,
        any_tool_used: true,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: crate::runtime::RuntimeModeSnapshot {
            current_mode: crate::runtime::RuntimeMode::Normal,
            wifi_sta_connected: true,
            boot_phase_active: false,
            pairing_required: false,
            pairing_state_known: false,
            voice_exclusive_active: false,
            background_maintenance_active: false,
            config_plane_alive: false,
            config_active: false,
            config_activity_phase: crate::runtime::ConfigActivityPhase::Idle,
            channel_plane_alive: true,
            voice_plane_alive: false,
            agent_plane_alive: true,
            external_wss_managed_present: false,
            external_wss_suspend_requested: false,
            external_wss_suspended: false,
            recovery_safe_mode_active: false,
            runtime_foreground: crate::runtime::RuntimeForegroundOverlay::default(),
            action_budget: crate::runtime::RuntimeModeActionBudget {
                allow_periodic_maintenance: true,
                allow_due_user_timers: true,
                allow_heartbeat_injection: true,
                allow_best_effort_delayed_tasks: true,
                allow_idle_self_runtime: true,
                allow_non_voice_outbound: true,
                allow_realtime_voice_connect: true,
                allow_external_wss_connect: true,
                require_external_wss_suspended: false,
            },
        },
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::PublicRuntime,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content(reply.clone()),
        telemetry,
    )
    .expect("finalize turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        observed.is_empty(),
        "public operational observability replies should bypass mental privacy review"
    );
    assert_eq!(finalized.reply.visible_text, reply);
    assert!(!finalized.mental_privacy_review.applied);
}

#[test]
fn finalize_turn_skips_full_privacy_review_without_disclosure_hit_for_governed_surface() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: r#"{"applies":true,"request_kind":"share_any","share_action":"allow_original","response":"继续公开当前答复","rationale":"governed path still reviews","touched_targets":[]}"#.to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "这是受保护的私域笔记。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-governed", "继续回答", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: crate::runtime::RuntimeModeSnapshot {
            current_mode: crate::runtime::RuntimeMode::Normal,
            wifi_sta_connected: true,
            boot_phase_active: false,
            pairing_required: false,
            pairing_state_known: false,
            voice_exclusive_active: false,
            background_maintenance_active: false,
            config_plane_alive: false,
            config_active: false,
            config_activity_phase: crate::runtime::ConfigActivityPhase::Idle,
            channel_plane_alive: true,
            voice_plane_alive: false,
            agent_plane_alive: true,
            external_wss_managed_present: false,
            external_wss_suspend_requested: false,
            external_wss_suspended: false,
            recovery_safe_mode_active: false,
            runtime_foreground: crate::runtime::RuntimeForegroundOverlay::default(),
            action_budget: crate::runtime::RuntimeModeActionBudget {
                allow_periodic_maintenance: true,
                allow_due_user_timers: true,
                allow_heartbeat_injection: true,
                allow_best_effort_delayed_tasks: true,
                allow_idle_self_runtime: true,
                allow_non_voice_outbound: true,
                allow_realtime_voice_connect: true,
                allow_external_wss_connect: true,
                require_external_wss_suspended: false,
            },
        },
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content("这是受治理的普通答复。".to_string()),
        telemetry,
    )
    .expect("finalize turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        observed.is_empty(),
        "governed replies without a disclosure adjudication hit should skip the full review round"
    );
    assert!(!finalized.mental_privacy_review.applied);
    assert_eq!(finalized.reply.visible_text, "这是受治理的普通答复。");
}

#[test]
fn finalize_turn_uses_privacy_review_for_private_boundary_surface() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: r#"{"applies":true,"request_kind":"share_private_material","share_action":"allow_summary","response":"我只能概括说明，不直接展示私域原文。","rationale":"private boundary still requires review","touched_targets":["inner_life"]}"#.to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "这是私域材料。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-private", "你心里怎么想的", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: runtime_mode_normal_snapshot(),
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::PrivateBoundary,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content("我可以概括说明，但不会直接展示私域原文。".to_string()),
        telemetry,
    )
    .expect("finalize turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1);
    assert_eq!(
        finalized.mental_privacy_review.action,
        crate::memory::MentalPrivacyShareAction::AllowSummary
    );
    assert!(!finalized.reply.visible_text.trim().is_empty());
}

#[test]
fn finalize_turn_uses_privacy_review_for_task_execution_surface() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: r#"{"applies":true,"request_kind":"share_any","share_action":"allow_original","response":"任务执行结果可以按当前答复交付。","rationale":"task execution still runs through review","touched_targets":[]}"#.to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let mut config = test_agent_loop_config();
    config.runtime.memory_system_kind = crate::memory::MemorySystemKind::LinuxFull;
    config.runtime.inner_life_store = Arc::new(LoadedInnerLifeStore {
        value: crate::memory::InnerLife {
            private_journal: "任务期间也可能触碰私域。".to_string(),
            ..crate::memory::InnerLife::default()
        },
    });
    let msg = PcMsg::new_inbound("qq_channel", "chat-task", "继续任务", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: true,
        any_tool_used: true,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: true,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: runtime_mode_normal_snapshot(),
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::TaskExecution,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content("任务已经执行完成，下面是结果。".to_string()),
        telemetry,
    )
    .expect("finalize turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1);
    assert!(!finalized.reply.visible_text.trim().is_empty());
}

#[test]
fn finalize_turn_returns_program_error_when_finalizer_washes_reply_empty() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(Vec::new()),
    };
    let mut http = DummyPlatformHttp;
    let config = test_agent_loop_config();
    let msg = PcMsg::new_inbound("qq_channel", "chat-empty-final", "查看系统状态", false)
        .expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: crate::runtime::RuntimeModeSnapshot {
            current_mode: crate::runtime::RuntimeMode::Normal,
            wifi_sta_connected: true,
            boot_phase_active: false,
            pairing_required: false,
            pairing_state_known: false,
            voice_exclusive_active: false,
            background_maintenance_active: false,
            config_plane_alive: false,
            config_active: false,
            config_activity_phase: crate::runtime::ConfigActivityPhase::Idle,
            channel_plane_alive: true,
            voice_plane_alive: false,
            agent_plane_alive: true,
            external_wss_managed_present: false,
            external_wss_suspend_requested: false,
            external_wss_suspended: false,
            recovery_safe_mode_active: false,
            runtime_foreground: crate::runtime::RuntimeForegroundOverlay::default(),
            action_budget: crate::runtime::RuntimeModeActionBudget {
                allow_periodic_maintenance: true,
                allow_due_user_timers: true,
                allow_heartbeat_injection: true,
                allow_best_effort_delayed_tasks: true,
                allow_idle_self_runtime: true,
                allow_non_voice_outbound: true,
                allow_realtime_voice_connect: true,
                allow_external_wss_connect: true,
                require_external_wss_suspended: false,
            },
        },
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::PublicRuntime,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };
    let raw = concat!(
        "[SYSTEM] hidden\n",
        "<surface_evidence surface=\"public_runtime\" authority=\"public_runtime_host\">\n",
        "board_info: ok\n",
        "</surface_evidence>\n"
    );

    let err = match self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content(raw.to_string()),
        telemetry,
    ) {
        Ok(_) => panic!("empty finalized replies must fail closed"),
        Err(err) => err,
    };

    assert_eq!(err.stage(), "artifact_only_reply");
}

#[test]
fn finalize_turn_returns_contract_error_when_governed_reply_contains_internal_artifact() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(Vec::new()),
    };
    let mut http = DummyPlatformHttp;
    let config = test_agent_loop_config();
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-empty-governed", "继续", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: runtime_mode_normal_snapshot(),
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let err = match self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content("这是答复。\n[SYSTEM] hidden".to_string()),
        telemetry,
    ) {
        Ok(_) => panic!("empty governed reply must fail closed"),
        Err(err) => err,
    };

    assert_eq!(err.stage(), "internal_artifact_reply");
}

#[test]
fn finalize_turn_rewrites_tool_backed_artifact_only_reply_into_programmatic_copy() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(Vec::new()),
    };
    let mut http = DummyPlatformHttp;
    let config = test_agent_loop_config();
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-empty-task", "继续任务", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: true,
        any_tool_used: true,
        tool_round_completion: ToolRoundCompletionTelemetry {
            had_mutating_effects: true,
            had_visible_outbound_side_effects: false,
            blocker: None,
        },
        external_content_used: false,
        task_execution_used: true,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: runtime_mode_normal_snapshot(),
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::TaskExecution,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };
    let raw = concat!(
        "<surface_evidence surface=\"task_execution\" authority=\"task_workspace\">\n",
        "workspace result\n",
        "</surface_evidence>\n"
    );

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content(raw.to_string()),
        telemetry,
    )
    .expect("finalize turn");

    assert_eq!(
        finalized.reply.visible_text,
        "这轮执行已经发生实际操作，但没有形成可交付的最终答复。"
    );
}

#[test]
fn finalize_turn_truth_guard_rewrites_obvious_future_action_narration() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(Vec::new()),
    };
    let mut http = DummyPlatformHttp;
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-truth-guard", "继续配置", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: runtime_mode_normal_snapshot(),
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content("我需要先检查当前邮件状态，然后继续配置。".to_string()),
        telemetry,
    )
    .expect("finalize turn");

    assert_eq!(
        finalized.reply.visible_text,
        "这轮还没有实际执行新的工具或任务步骤，也还没有产生新结果。"
    );
}

#[test]
fn finalize_turn_truth_guard_keeps_truthful_blocker_reply() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(Vec::new()),
    };
    let mut http = DummyPlatformHttp;
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-truth-blocker", "继续配置", false).expect("message");
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency::default(),
        delivery: DeliveryReport::default(),
        artifact_bundle: None,
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        runtime_mode: runtime_mode_normal_snapshot(),
        deliberation_class: crate::memory::TurnDeliberationClass::Standard,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &llm,
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        WorkerOutcome::Content("当前还缺授权码，无法继续。".to_string()),
        telemetry,
    )
    .expect("finalize turn");

    assert_eq!(finalized.reply.visible_text, "当前还缺授权码，无法继续。");
}

#[test]
fn merge_reply_artifact_bundle_rejects_distinct_current_chat_primary_bodies() {
    let mut slot = Some(
        crate::agent::final_reply::ReplyArtifactBundle::current_chat_primary(
            crate::bus::CanonicalMessageBody::text("first"),
        ),
    );
    let err = merge_reply_artifact_bundle(
        &mut slot,
        crate::agent::final_reply::ReplyArtifactBundle::current_chat_primary(
            crate::bus::CanonicalMessageBody::Card(crate::bus::CardBody {
                format: crate::bus::CardFormat::Interactive,
                payload_json: serde_json::json!({"header":{"title":"second"}}),
                fallback_text: String::new(),
            }),
        ),
    )
    .expect_err("distinct primary artifacts should fail");

    assert_eq!(err.stage(), "reply_artifact_bundle_conflict");
}

#[test]
fn deliver_turn_uses_artifact_bundle_body_with_canonical_content_projection() {
    let (outbound_tx, outbound_rx, _) = crate::bus::new_inbound_channel(4);
    let msg = PcMsg::new_inbound("feishu", "chat-artifact", "继续", false).expect("message");
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new("构建已通过".to_string()),
        artifact_bundle: Some(
            crate::agent::final_reply::ReplyArtifactBundle::current_chat_primary(
                crate::bus::CanonicalMessageBody::Card(crate::bus::CardBody {
                    format: crate::bus::CardFormat::Interactive,
                    payload_json: serde_json::json!({"header":{"title":"Build passed"}}),
                    fallback_text: String::new(),
                }),
            ),
        ),
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: None,
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "构建已通过".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "构建已通过".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let config = test_agent_loop_config();
    let handoff = delivery_handoff::deliver_turn(&outbound_tx, &msg, &finalized, &config);
    assert!(handoff.delivered);

    let outbound = outbound_rx.try_recv().expect("outbound reply");
    assert_eq!(outbound.content, "构建已通过");
    assert!(matches!(
        outbound.body,
        crate::bus::CanonicalMessageBody::Card(crate::bus::CardBody {
            format: crate::bus::CardFormat::Interactive,
            ..
        })
    ));
}

#[test]
fn deliver_turn_adds_terminal_success_reaction_after_primary_reply() {
    let (outbound_tx, outbound_rx, _) = crate::bus::new_inbound_channel(4);
    let msg = PcMsg::new_inbound("telegram", "chat-1", "继续", false)
        .expect("message")
        .with_inbound_provenance(
            crate::bus::MessageTransport::Poll,
            "9",
            "",
            "telegram_message:9",
        );
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new("构建已通过".to_string()),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: None,
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "构建已通过".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "构建已通过".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let mut config = test_agent_loop_config();
    let mut app_config = crate::AppConfig::load_from_env();
    app_config.enabled_channel = crate::CHANNEL_TELEGRAM.to_string();
    app_config.tg_token = "tg-token".to_string();
    config.channel_capability_registry =
        Arc::new(crate::build_channel_capability_registry(&app_config, false));
    let handoff = delivery_handoff::deliver_turn(&outbound_tx, &msg, &finalized, &config);
    assert!(handoff.delivered);

    let reply = outbound_rx.try_recv().expect("primary reply");
    assert_eq!(reply.content, "构建已通过");
    assert_eq!(reply.outbound_kind, crate::bus::OutboundKind::Primary);
    let reaction = outbound_rx.try_recv().expect("terminal reaction");
    assert_eq!(reaction.outbound_kind, crate::bus::OutboundKind::Visibility);
    assert_eq!(reaction.platform_message_id, "9");
    match reaction.body {
        crate::bus::CanonicalMessageBody::PlatformNative(native) => {
            assert_eq!(native.platform_type, "telegram_message_reaction");
            assert_eq!(native.payload_json["emoji"], "✅");
        }
        other => panic!("expected reaction body, got {other:?}"),
    }
}

#[test]
fn configure_ui_stream_silent_reply_emits_terminal_error() {
    let config = test_agent_loop_config();
    let opened = config.chat_streams.try_open().expect("open stream");
    let stream_id = opened.stream_id.clone();
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let mut msg = PcMsg::new_inbound(
        crate::chat_stream::CHANNEL_CONFIGURE_UI_CHAT,
        "configure-ui:default",
        "hello",
        false,
    )
    .expect("message");
    msg.req_id = Some(stream_id);
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new("SILENT".to_string()),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: true,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: None,
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "SILENT".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "SILENT".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff::default(),
    );

    let error_frame =
        String::from_utf8(opened.receiver.recv().expect("error frame")).expect("utf8 error frame");
    let done_frame =
        String::from_utf8(opened.receiver.recv().expect("done frame")).expect("utf8 done frame");
    assert!(error_frame.contains("event: error"));
    assert!(error_frame.contains("chat.no_response"));
    assert!(done_frame.contains("event: done"));
}

#[test]
fn execute_turn_treats_stop_marker_as_plain_text_after_stop_semantics_removal() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "[STOP] 好的，已停止。".to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = crate::tools::ToolRegistry::new();
    let config = test_agent_loop_config();
    let msg = PcMsg::new_inbound("qq_channel", "chat-1", "停止一下", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn { outcome, .. } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-stop-text",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    assert!(matches!(outcome, WorkerOutcome::Content(ref text) if text == "[STOP] 好的，已停止。"));
}

#[test]
fn handle_worker_path_error_keeps_empty_final_reply_out_of_maintenance_copy() {
    let config = test_agent_loop_config();
    let mut msg =
        PcMsg::new_inbound("qq_channel", "chat-empty-final", "继续", false).expect("message");
    let (user_inbound_tx, _user_inbound_rx, _) = crate::bus::new_user_inbound_channel(8);
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (outbound_tx, outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut llm_failure_count = HashMap::new();
    let mut turn_ledger = build_turn_ledger_start(&msg, now_unix_ms());

    self::worker_error::handle_worker_path_error(
        crate::error::Error::config("artifact_only_reply", "reply_surface=governed_conversation"),
        AGENT_LOOP_TAG,
        &mut msg,
        UiLocale::Zh,
        Instant::now(),
        0,
        0,
        0,
        42,
        &mut llm_failure_count,
        &user_inbound_tx,
        &system_inbound_tx,
        &outbound_tx,
        &config,
        &mut turn_ledger,
    );

    let outbound = outbound_rx.try_recv().expect("outbound error reply");
    assert_eq!(
        outbound.content,
        tr(UiMessage::OperationFailed, UiLocale::Zh)
    );
    assert_eq!(
        turn_ledger.reply_preview,
        normalize_turn_preview(&tr(UiMessage::OperationFailed, UiLocale::Zh))
    );
    assert_eq!(turn_ledger.outbound_source, "chat-failure");
    assert_eq!(turn_ledger.canonical_reply_source, "");
    assert_eq!(turn_ledger.reason, "chat_failure_copy");
    assert!(llm_failure_count.is_empty());
}

#[test]
fn handle_worker_path_error_adds_terminal_failure_reaction_after_visible_reply() {
    let mut config = test_agent_loop_config();
    let mut app_config = crate::AppConfig::load_from_env();
    app_config.enabled_channel = crate::CHANNEL_TELEGRAM.to_string();
    app_config.tg_token = "tg-token".to_string();
    config.channel_capability_registry =
        Arc::new(crate::build_channel_capability_registry(&app_config, false));

    let mut msg = PcMsg::new_inbound("telegram", "chat-failure-reaction", "继续", false)
        .expect("message")
        .with_inbound_provenance(
            crate::bus::MessageTransport::Poll,
            "9",
            "",
            "telegram_message:9",
        );
    msg.req_id = Some("req-worker-failure".to_string());
    let (user_inbound_tx, _user_inbound_rx, _) = crate::bus::new_user_inbound_channel(8);
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (outbound_tx, outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut llm_failure_count = HashMap::new();
    let mut turn_ledger = build_turn_ledger_start(&msg, now_unix_ms());

    self::worker_error::handle_worker_path_error(
        crate::error::Error::config("artifact_only_reply", "reply_surface=governed_conversation"),
        AGENT_LOOP_TAG,
        &mut msg,
        UiLocale::Zh,
        Instant::now(),
        0,
        0,
        0,
        42,
        &mut llm_failure_count,
        &user_inbound_tx,
        &system_inbound_tx,
        &outbound_tx,
        &config,
        &mut turn_ledger,
    );

    let reply = outbound_rx.try_recv().expect("visible failure reply");
    assert_eq!(reply.content, tr(UiMessage::OperationFailed, UiLocale::Zh));
    assert_eq!(reply.outbound_kind, crate::bus::OutboundKind::Primary);

    let reaction = outbound_rx.try_recv().expect("failure reaction");
    assert_eq!(reaction.outbound_kind, crate::bus::OutboundKind::Visibility);
    assert_eq!(reaction.req_id.as_deref(), Some("req-worker-failure"));
    assert_eq!(reaction.platform_message_id, "9");
    match reaction.body {
        crate::bus::CanonicalMessageBody::PlatformNative(native) => {
            assert_eq!(native.platform_type, "telegram_message_reaction");
            assert_eq!(native.payload_json["emoji"], "⚠️");
        }
        other => panic!("expected reaction body, got {other:?}"),
    }
}

#[test]
fn complete_turn_persists_inbound_provenance_and_reply_sources() {
    let turn_ledger_store = Arc::new(RecordingTurnLedgerStore::default());
    let turn_continuity_evidence_store = Arc::new(RecordingTurnContinuityEvidenceStore::default());
    let mut config = test_agent_loop_config();
    config.runtime.turn_ledger_store =
        Arc::clone(&turn_ledger_store) as Arc<dyn TurnLedgerStore + Send + Sync>;
    config.runtime.turn_continuity_evidence_store = Arc::clone(&turn_continuity_evidence_store)
        as Arc<dyn TurnContinuityEvidenceStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound("qq_channel", "chat-ledger", "继续", false).expect("message");
    msg.req_id = Some("req-ledger".to_string());
    msg.source_transport = crate::bus::MessageTransport::Wss;
    msg.platform_message_id = "msg-123".to_string();
    msg.platform_event_id = "evt-456".to_string();
    msg.inbound_dedup_key = "qq_message:msg-123".to_string();
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new("好的，继续。".to_string()),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: Some(TurnObservationLedger {
            execution_class: TurnExecutionClass::DirectReply,
            deliberation_class: TurnDeliberationClass::Standard,
            final_outcome: "final_answer".to_string(),
            pressure: TurnPersonaPressureLevel::Normal,
            mode: TurnModeSnapshotLedger {
                current_mode: "normal".to_string(),
                allow_non_voice_outbound: true,
                allow_idle_self_runtime: true,
            },
            tool_path: TurnToolPathLedger {
                path: String::new(),
                tool_calls: 0,
                react_rounds: 1,
                current_primary_delivered: false,
            },
            blocker: Some(TurnBlockerLedger {
                kind: "needs_user_facts".to_string(),
                failed_calls: 0,
                total_calls: 0,
            }),
        }),
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "好的，继续。".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "好的，继续。".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );

    let relationship_id = crate::memory::relationship_scope_id(&msg.channel, &msg.chat_id);
    let stored = turn_ledger_store
        .get(&relationship_id)
        .expect("turn ledger get")
        .expect("stored turn ledger");
    assert_eq!(stored.req_id, "req-ledger");
    assert_eq!(stored.source_transport, crate::bus::MessageTransport::Wss);
    assert_eq!(stored.platform_message_id, "msg-123");
    assert_eq!(stored.platform_event_id, "evt-456");
    assert_eq!(stored.inbound_dedup_key, "qq_message:msg-123");
    assert_eq!(stored.outbound_source, "reply");
    assert_eq!(stored.canonical_reply_source, "final_answer");
    assert_eq!(stored.reason, "final_answer");
    let evidence = turn_continuity_evidence_store
        .list_recent(&relationship_id, 1)
        .expect("turn continuity evidence get");
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].canonical_reply_source, "final_answer");
    assert!(evidence[0].final_reply_delivered);
}

#[test]
fn complete_turn_persists_governance_ledgers_for_task_execution_reply() {
    let turn_ledger_store = Arc::new(RecordingTurnLedgerStore::default());
    let mut config = test_agent_loop_config();
    config.runtime.turn_ledger_store =
        Arc::clone(&turn_ledger_store) as Arc<dyn TurnLedgerStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let msg = PcMsg::new_inbound("qq_channel", "chat-governance", "继续", false).expect("message");
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let subject_state = SubjectState {
        identity_anchor: "board beetle".to_string(),
        governance_mode: "adaptive".to_string(),
        relationship_state: "steady".to_string(),
        response_mode: "protective_brief".to_string(),
        task_scope: "brief".to_string(),
        initiative_posture: "hold".to_string(),
        relationship_posture: "warm".to_string(),
        resource_posture: "normal_budget".to_string(),
        boundary_mode: "explain_without_quote".to_string(),
        ..SubjectState::default()
    };
    let soul_feedback_projection = SoulFeedbackProjection {
        reply: crate::agent::soul_feedback::SoulReplyFeedback {
            applied: true,
            identity_anchor: "board beetle".to_string(),
            response_mode: "protective_brief".to_string(),
            relationship_posture: "warm".to_string(),
            expression_mode: "calm".to_string(),
            signal_layers: vec!["self_authored_core".to_string()],
        },
        initiative: crate::agent::soul_feedback::SoulInitiativeFeedback {
            applied: true,
            governance_mode: "adaptive".to_string(),
            initiative_posture: "hold".to_string(),
            compact_reply: false,
            explicit_blocker: true,
            signal_layers: vec!["subject_state".to_string()],
        },
        strategy: crate::agent::soul_feedback::SoulStrategyFeedback {
            applied: true,
            current_mode: "steady".to_string(),
            next_focus: "protect continuity".to_string(),
            idle_enabled: true,
            idle_interval_secs: 900,
            post_reply_self_runtime_enqueued: false,
            signal_layers: vec!["autonomy_strategy".to_string()],
        },
    };
    let mental_privacy_adjudication = crate::memory::MentalPrivacyDisclosureAdjudication {
        request_kind: "boundary_touch".to_string(),
        share_action: crate::memory::MentalPrivacyShareAction::ExplainWithoutQuote,
        targets: vec!["self_model".to_string()],
        rationale: "hold boundary".to_string(),
        response_guidance: "stay relational".to_string(),
        response_mode: "relational_explanation".to_string(),
        acknowledge_boundary: true,
        relational_frame: "steady".to_string(),
        boundary_explanation_style: "direct".to_string(),
        repair_signal: String::new(),
        disclosure_risk_note: String::new(),
    };
    let persona_priority_adjudication = PersonaPriorityAdjudication {
        stance_summary: "hold self first".to_string(),
        rationale: "protect continuity".to_string(),
        priority_order: vec![
            "self_authored_core".to_string(),
            "boundary".to_string(),
            "user_contract".to_string(),
        ],
        response_mode: "protective_brief".to_string(),
        task_scope: "brief".to_string(),
        initiative_posture: "hold".to_string(),
        relationship_posture: "warm".to_string(),
        resource_posture: "normal_budget".to_string(),
        response_guidance: "stay compact".to_string(),
    };
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(
            "这轮先把治理快照带进任务回复。".to_string(),
        ),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: Some(TurnObservationLedger {
            execution_class: TurnExecutionClass::DirectReply,
            deliberation_class: TurnDeliberationClass::Standard,
            final_outcome: "final_answer".to_string(),
            pressure: TurnPersonaPressureLevel::Normal,
            mode: TurnModeSnapshotLedger {
                current_mode: "normal".to_string(),
                allow_non_voice_outbound: true,
                allow_idle_self_runtime: true,
            },
            tool_path: TurnToolPathLedger {
                path: String::new(),
                tool_calls: 0,
                react_rounds: 1,
                current_primary_delivered: false,
            },
            blocker: Some(TurnBlockerLedger {
                kind: "needs_user_facts".to_string(),
                failed_calls: 0,
                total_calls: 0,
            }),
        }),
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "这轮先把治理快照带进任务回复。".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "这轮先把治理快照带进任务回复。".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: true,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::TaskExecution,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: Some(subject_state),
        soul_feedback_projection: Some(soul_feedback_projection),
        mental_privacy_adjudication: Some(mental_privacy_adjudication),
        persona_priority_adjudication: Some(persona_priority_adjudication),
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );

    let relationship_id = crate::memory::relationship_scope_id(&msg.channel, &msg.chat_id);
    let stored = turn_ledger_store
        .get(&relationship_id)
        .expect("turn ledger get")
        .expect("stored turn ledger");
    assert_eq!(
        stored
            .subject_state
            .as_ref()
            .map(|ledger| ledger.governance_mode.as_str()),
        Some("adaptive")
    );
    assert_eq!(
        stored
            .persona
            .as_ref()
            .and_then(|ledger| ledger.priority.as_ref())
            .map(|ledger| ledger.response_mode.as_str()),
        Some("protective_brief")
    );
    assert_eq!(
        stored
            .soul_feedback
            .as_ref()
            .map(|ledger| ledger.reply.identity_anchor.as_str()),
        Some("board beetle")
    );
    assert!(stored
        .soul_feedback
        .as_ref()
        .is_some_and(|ledger| ledger.strategy.idle_enabled));
}

#[test]
fn build_turn_persona_ledger_marks_interrupt_scope() {
    let review = crate::memory::MentalPrivacyReviewOutcome {
        reply_content: "好的".to_string(),
        action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
        applied: false,
        touched_targets: Vec::new(),
    };
    let persona = self::worker_governance::build_turn_persona_ledger(
        crate::orchestrator::PressureLevel::Normal,
        0,
        false,
        true,
        None,
        None,
        &review,
        false,
    )
    .expect("persona ledger");
    assert_eq!(persona.reply_scope, "interrupt");
}

#[derive(serde::Deserialize)]
struct TaskExecutionJsonProbe {
    answer: String,
}

#[test]
fn parse_task_execution_json_probe_accepts_fenced_json() {
    let parsed: TaskExecutionJsonProbe = self::task_execution_support::parse_task_execution_json(
        "```json\n{\"answer\":\"ok\"}\n```",
        "task_execution_probe",
    )
    .expect("parsed");
    assert_eq!(parsed.answer, "ok");
}

fn runtime_mode_normal_snapshot() -> crate::runtime::RuntimeModeSnapshot {
    crate::runtime::RuntimeModeSnapshot {
        current_mode: crate::runtime::RuntimeMode::Normal,
        wifi_sta_connected: true,
        boot_phase_active: false,
        pairing_required: false,
        pairing_state_known: false,
        voice_exclusive_active: false,
        background_maintenance_active: false,
        config_plane_alive: false,
        config_active: false,
        config_activity_phase: crate::runtime::ConfigActivityPhase::Idle,
        channel_plane_alive: true,
        voice_plane_alive: false,
        agent_plane_alive: true,
        external_wss_managed_present: false,
        external_wss_suspend_requested: false,
        external_wss_suspended: false,
        recovery_safe_mode_active: false,
        runtime_foreground: crate::runtime::RuntimeForegroundOverlay::default(),
        action_budget: crate::runtime::RuntimeModeActionBudget {
            allow_periodic_maintenance: true,
            allow_due_user_timers: true,
            allow_heartbeat_injection: true,
            allow_best_effort_delayed_tasks: true,
            allow_idle_self_runtime: true,
            allow_non_voice_outbound: true,
            allow_realtime_voice_connect: true,
            allow_external_wss_connect: true,
            require_external_wss_suspended: false,
        },
    }
}

#[test]
fn execute_turn_embedded_tool_backed_greeting_drift_stays_on_direct_reply_path() {
    let llm = SequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "你好！很高兴见到你。有什么我可以帮你的吗？".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::Embedded;
    let msg = PcMsg::new_inbound("qq_channel", "chat-ops", "查看系统状态", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn { outcome, telemetry } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-public-runtime-greeting-drift",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let WorkerOutcome::Content(delivered) = outcome;
    assert_eq!(delivered, "你好！很高兴见到你。有什么我可以帮你的吗？");
    assert_eq!(telemetry.reply_surface, ReplySurface::GovernedConversation);
}

#[test]
fn execute_turn_does_not_run_request_semantics_probe_before_public_runtime_tool_turn() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "系统状态正常。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound("qq_channel", "chat-ops", "查看系统状态", false).expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-request-semantics-probe",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 2, "{observed:#?}");
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("Request Semantics Probe")),
        "{observed:#?}"
    );
    assert!(
        observed.iter().any(|request| request.tool_count == 1),
        "{observed:#?}"
    );
    assert_eq!(
        executed.telemetry.delivery.edit_phase_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_planner_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_action_header_updates_sent,
        0
    );
    assert_eq!(executed.telemetry.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(
        executed
            .telemetry
            .delivery
            .edit_terminal_header_updates_sent,
        0
    );
}

#[test]
fn execute_turn_resume_action_turn_does_not_run_request_semantics_probe() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "继续配置。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let execution_state_store = Arc::new(StubExecutionStateStore {
        entries: Mutex::new(HashMap::from([(
            "chat-config".to_string(),
            ExecutionState {
                status: crate::memory::ExecutionStatus::Active,
                goal: "配置 QQ 邮箱账户".to_string(),
                next_action: "等待用户补充授权码后继续配置".to_string(),
                updated_at: 9,
                ..ExecutionState::default()
            },
        )])),
    });
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-config",
        "授权码是 hqvqcibpdvqgbdba",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-active-action-supply-probe",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 2, "{observed:#?}");
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("Request Semantics Probe")),
        "{observed:#?}"
    );
    assert!(
        observed.iter().any(|request| request.tool_count == 1),
        "{observed:#?}"
    );
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("## Task Execution Planner")),
        "{observed:#?}"
    );
    assert_eq!(
        executed.telemetry.delivery.edit_phase_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_planner_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_action_header_updates_sent,
        0
    );
    assert_eq!(executed.telemetry.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(
        executed
            .telemetry
            .delivery
            .edit_terminal_header_updates_sent,
        0
    );
}

#[test]
fn execute_turn_structured_tool_blocker_short_circuits_second_llm_round() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "[tool_use]".to_string(),
            stop_reason: StopReason::ToolUse,
            tool_calls: Some(vec![crate::llm::ToolCall {
                id: "call_1".to_string(),
                name: "office_config".to_string(),
                input: r#"{"op":"apply_account"}"#.to_string(),
            }]),
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry_with_protocols(
        &[("office_config", ToolLlmVisibility::user_only())],
        &[(
            "office_config",
            ToolProtocolContract::operation_envelope_json_with_rich_blockers(),
        )],
    );
    registry.register(Box::new(StubBlockingOfficeConfigTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-blocker", "帮我配置邮箱", false).expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-structured-tool-blocker",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(
        delivered,
        "要继续这一步，还需要你告诉我 `identity_class`。可选值：work / personal。"
    );
}

#[test]
fn execute_turn_structured_choice_blocker_renders_programmatic_selection_question() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "[tool_use]".to_string(),
            stop_reason: StopReason::ToolUse,
            tool_calls: Some(vec![crate::llm::ToolCall {
                id: "call_1".to_string(),
                name: "mail".to_string(),
                input: r#"{"op":"list"}"#.to_string(),
            }]),
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry_with_protocols(
        &[("mail", ToolLlmVisibility::user_only())],
        &[(
            "mail",
            ToolProtocolContract::operation_envelope_json_with_rich_blockers(),
        )],
    );
    registry.register(Box::new(StubChoiceBlockingTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound("qq_channel", "chat-choice-blocker", "帮我查邮件", false)
        .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-structured-choice-blocker",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(
        delivered,
        "要继续这一步，还需要你选择 `account_key`。可选值：Work mail (`mail-work`) / Personal mail (`mail-personal`)。"
    );
}

#[test]
fn execute_turn_structured_multi_field_blocker_renders_all_missing_fields_programmatically() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "[tool_use]".to_string(),
            stop_reason: StopReason::ToolUse,
            tool_calls: Some(vec![crate::llm::ToolCall {
                id: "call_1".to_string(),
                name: "office_config".to_string(),
                input: r#"{"op":"apply_account"}"#.to_string(),
            }]),
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry_with_protocols(
        &[("office_config", ToolLlmVisibility::user_only())],
        &[(
            "office_config",
            ToolProtocolContract::operation_envelope_json_with_rich_blockers(),
        )],
    );
    registry.register(Box::new(StubMultiFieldBlockingTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-multi-field-blocker",
        "帮我配置邮箱",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-structured-multi-field-blocker",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(
        delivered,
        "要继续这一步，还需要你补充这些信息：1. `identity_class`（可选值：work / personal）；2. `mail_imap_host`。"
    );
}

#[test]
fn execute_turn_unavailable_tool_uses_shared_programmatic_unsupported_blocker() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "[tool_use]".to_string(),
            stop_reason: StopReason::ToolUse,
            tool_calls: Some(vec![crate::llm::ToolCall {
                id: "call_1".to_string(),
                name: "ghost_tool".to_string(),
                input: "{}".to_string(),
            }]),
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let registry = crate::tools::ToolRegistry::new();
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-unsupported-blocker",
        "继续处理这个任务",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-unsupported-blocker",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(
        delivered,
        "这一步当前不可用：tool `ghost_tool`; reason `not_available_in_current_runtime`。"
    );
}

#[test]
fn execute_turn_runtime_capability_blocked_tool_uses_shared_programmatic_runtime_blocker() {
    with_runtime_capabilities_restored(|| {
        crate::orchestrator::update_runtime_capability(
            crate::orchestrator::RuntimeCapabilityUpdate {
                id: crate::orchestrator::RUNTIME_CAPABILITY_NETWORK_OUTBOUND_HTTP,
                status: crate::orchestrator::RuntimeCapabilityStatus::Offline,
                reason: crate::orchestrator::RuntimeCapabilityReason::UpstreamUnavailable,
                observed_at_secs: 42,
                recovery_hint: None,
            },
        );

        let observed = Arc::new(Mutex::new(Vec::new()));
        let llm = ObservedSequenceStubLlm {
            responses: Mutex::new(vec![LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "network_probe".to_string(),
                    input: "{}".to_string(),
                }]),
            }]),
            observed: Arc::clone(&observed),
        };
        let mut http = DummyPlatformHttp;
        let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
        let mut registry =
            test_registry(&[("network_probe", ToolLlmVisibility::user_and_system())]);
        registry.register(Box::new(StubCapabilityBoundTool));
        let mut config = test_agent_loop_config();
        config.strategy = AgentRunStrategy::LinuxEnhanced;
        let msg = PcMsg::new_inbound(
            "qq_channel",
            "chat-runtime-blocked-tool",
            "继续处理这个任务",
            false,
        )
        .expect("message");
        let mut repeat = HashMap::new();

        let executed = turn_execution::execute_turn(
            &mut http,
            &llm,
            &msg,
            &outbound_tx,
            "req-runtime-blocked-tool",
            &registry,
            &config,
            &mut repeat,
            UiLocale::Zh,
        )
        .expect("execute turn");

        let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(observed.len(), 1, "{observed:#?}");
        let WorkerOutcome::Content(delivered) = executed.outcome;
        assert_eq!(
            delivered,
            "这一步当前被运行时条件阻塞：tool `network_probe`; sub_capability `network.outbound_http`; status `offline`; reason `upstream_unavailable`; recovery_hint `wait_for_network_recovery`。"
        );
    });
}

#[test]
fn execute_turn_repeated_tool_protocol_violation_stops_without_extra_llm_round() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let invalid_call = || LlmResponse {
        content: "[tool_use]".to_string(),
        stop_reason: StopReason::ToolUse,
        tool_calls: Some(vec![crate::llm::ToolCall {
            id: "call_memory".to_string(),
            name: "memory_search".to_string(),
            input: "{query: conversation history, limit: }".to_string(),
        }]),
    };
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            invalid_call(),
            invalid_call(),
            LlmResponse {
                content: "should not need a third LLM round".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("memory_search", ToolLlmVisibility::user_only())]);
    registry.register(Box::new(StubMemorySearchTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::Embedded;
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-protocol-loop", "继续", false).expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-repeated-protocol-violation",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(
        observed.len(),
        2,
        "second protocol violation must terminate locally instead of asking the LLM again"
    );
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(delivered, tr(UiMessage::OperationFailed, UiLocale::Zh));
    assert_eq!(executed.telemetry.latency.react_rounds, 2);
    assert_eq!(executed.telemetry.latency.tool_calls, 2);
}

#[test]
fn execute_turn_task_like_chinese_free_text_protocol_violation_never_executes_tool() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let captured_args = Arc::new(Mutex::new(Vec::new()));
    let invalid_call = || {
        LlmResponse {
        content: "[tool_use]".to_string(),
        stop_reason: StopReason::ToolUse,
        tool_calls: Some(vec![crate::llm::ToolCall {
            id: "call_task_like".to_string(),
            name: "argument_capture".to_string(),
            input: "{op: create, title: 备忘：在测试 ESP32-S3（esp32sp）, detail: 用户当前正在测试 ESP32-S3 开发板/固件，代号 esp32sp。设备运行正常，WiFi 已连接，资源充裕。, priority: low}".to_string(),
        }]),
    }
    };
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            invalid_call(),
            invalid_call(),
            LlmResponse {
                content: "should not need a third LLM round".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry_with_protocols(
        &[("argument_capture", ToolLlmVisibility::user_only())],
        &[(
            "argument_capture",
            ToolProtocolContract::operation_envelope_json_with_rich_blockers(),
        )],
    );
    registry.register(Box::new(StubArgumentCaptureTool {
        observed_args: Arc::clone(&captured_args),
    }));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::Embedded;
    let msg = PcMsg::new_inbound("qq_channel", "chat-task-like-protocol", "记一下", false)
        .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-task-like-protocol",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 2);
    let captured_args = captured_args.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        captured_args.is_empty(),
        "protocol-invalid arguments must not reach the tool"
    );
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(delivered, tr(UiMessage::OperationFailed, UiLocale::Zh));
    assert_eq!(executed.telemetry.latency.react_rounds, 2);
    assert_eq!(executed.telemetry.latency.tool_calls, 2);
}

#[test]
fn execute_turn_tool_protocol_violation_allows_one_successful_repair() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_memory_bad".to_string(),
                    name: "memory_search".to_string(),
                    input: "{query: conversation history, limit: }".to_string(),
                }]),
            },
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_memory_good".to_string(),
                    name: "memory_search".to_string(),
                    input: r#"{"query":"conversation history","limit":3}"#.to_string(),
                }]),
            },
            LlmResponse {
                content: "已完成。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("memory_search", ToolLlmVisibility::user_only())]);
    registry.register(Box::new(StubMemorySearchTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::Embedded;
    let msg =
        PcMsg::new_inbound("qq_channel", "chat-protocol-repair", "继续", false).expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-protocol-repair",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 3);
    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(delivered, "已完成。");
    assert_eq!(executed.telemetry.latency.react_rounds, 3);
    assert_eq!(executed.telemetry.latency.tool_calls, 2);
}

#[test]
fn execute_turn_normalizes_flat_json_like_tool_args_before_protocol_repair() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let captured_args = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_capture".to_string(),
                    name: "argument_capture".to_string(),
                    input: "{op: query, kind: fact, topic: 随手记}".to_string(),
                }]),
            },
            LlmResponse {
                content: "已处理。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("argument_capture", ToolLlmVisibility::user_only())]);
    registry.register(Box::new(StubArgumentCaptureTool {
        observed_args: Arc::clone(&captured_args),
    }));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::Embedded;
    let msg = PcMsg::new_inbound("qq_channel", "chat-json-like-tool-args", "随手记", false)
        .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-json-like-tool-args",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(delivered, "已处理。");
    assert_eq!(executed.telemetry.latency.react_rounds, 2);
    assert_eq!(executed.telemetry.latency.tool_calls, 1);
    let captured_args = captured_args.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(captured_args.len(), 1, "{captured_args:#?}");
    let normalized: serde_json::Value =
        serde_json::from_str(&captured_args[0]).expect("tool args are strict JSON");
    assert_eq!(
        normalized,
        serde_json::json!({"op":"query","kind":"fact","topic":"随手记"})
    );
}

#[test]
fn execute_turn_group_active_action_tool_round_suppresses_edit_header_visible_text_copy() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "当前主机 beetle 在线，可继续配置 QQ 邮箱。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let active_work_store = Arc::new(StubActiveWorkStore {
        entries: Mutex::new(HashMap::from([(
            "chat-group-config".to_string(),
            crate::agent::ActiveWorkRecord {
                kind: crate::agent::ActiveWorkKind::InteractiveAction,
                title: "配置 QQ 邮箱账户".to_string(),
                status: crate::agent::ForegroundWorkStatus::Running,
                continuity_open: true,
                blocks_background_llm: true,
                progress_summary: "账户草案已创建".to_string(),
                blocker: String::new(),
                next_action: "等待用户继续配置".to_string(),
                recent_outcome: String::new(),
                active_artifact_refs: Vec::new(),
                updated_at: 9,
            },
        )])),
    });
    config.runtime.active_work_store =
        Arc::clone(&active_work_store) as Arc<dyn crate::agent::ActiveWorkStore + Send + Sync>;
    let msg = PcMsg::new_inbound("qq_channel", "chat-group-config", "继续", true).expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-group-active-action-tool-round",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 2, "{observed:#?}");
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("Request Semantics Probe")),
        "{observed:#?}"
    );
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("## Task Execution Planner")),
        "{observed:#?}"
    );
    assert_eq!(
        observed[0].tool_choice,
        ToolChoicePolicy::Require,
        "{observed:#?}"
    );
    assert_eq!(observed[0].tool_count, 1, "{observed:#?}");
    assert_eq!(
        executed.telemetry.delivery.edit_phase_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_planner_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_action_header_updates_sent,
        0
    );
    assert_eq!(executed.telemetry.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(
        executed
            .telemetry
            .delivery
            .edit_terminal_header_updates_sent,
        0
    );
}

#[test]
fn execute_turn_action_request_without_tool_use_avoids_fake_started_and_blocked_edit_header_visibility(
) {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "请先提供 QQ 邮箱的授权码，我才能继续配置。".to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-action-without-tool-use",
        "帮我配置 QQ 邮箱账户",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-action-without-tool-use",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(delivered, "请先提供 QQ 邮箱的授权码，我才能继续配置。");
    assert_eq!(
        executed.telemetry.delivery.edit_phase_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_planner_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_action_header_updates_sent,
        0
    );
    assert_eq!(executed.telemetry.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(
        executed
            .telemetry
            .delivery
            .edit_terminal_header_updates_sent,
        0
    );
    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
}

#[test]
fn execute_turn_action_request_without_tool_use_uses_receipt_only_before_truth_guard() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "让我先检查当前邮件状态，然后继续配置。".to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-action-truth-guard",
        "帮我配置 QQ 邮箱账户",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-action-truth-guard",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &SequenceStubLlm {
            responses: Mutex::new(Vec::new()),
        },
        &config,
        &msg,
        UiLocale::Zh,
        Instant::now(),
        executed.outcome,
        executed.telemetry,
    )
    .expect("finalize turn");

    let delivered = finalized.reply.visible_text;
    assert_eq!(
        delivered,
        "这轮还没有实际执行新的工具或任务步骤，也还没有产生新结果。"
    );
    assert_eq!(finalized.delivery.edit_phase_header_updates_sent, 0);
    assert_eq!(finalized.delivery.edit_planner_header_updates_sent, 0);
    assert_eq!(finalized.delivery.edit_action_header_updates_sent, 0);
    assert_eq!(finalized.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(finalized.delivery.edit_terminal_header_updates_sent, 0);
    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
}

#[test]
fn execute_turn_active_action_without_tool_use_keeps_blocker_truth_without_fake_edit_header_visibility(
) {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![LlmResponse {
            content: "请把 SMTP 授权码也发我，我才能继续配置。".to_string(),
            stop_reason: StopReason::EndTurn,
            tool_calls: None,
        }]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let active_work_store = Arc::new(StubActiveWorkStore {
        entries: Mutex::new(HashMap::from([(
            "chat-active-action-without-tool-use".to_string(),
            crate::agent::ActiveWorkRecord {
                kind: crate::agent::ActiveWorkKind::InteractiveAction,
                title: "配置 QQ 邮箱账户".to_string(),
                status: crate::agent::ForegroundWorkStatus::AwaitingUser,
                continuity_open: true,
                blocks_background_llm: true,
                progress_summary: "账户草案已创建".to_string(),
                blocker: "缺少 SMTP 授权码".to_string(),
                next_action: "等待用户补充 SMTP 授权码".to_string(),
                recent_outcome: String::new(),
                active_artifact_refs: Vec::new(),
                updated_at: 9,
            },
        )])),
    });
    config.runtime.active_work_store =
        Arc::clone(&active_work_store) as Arc<dyn crate::agent::ActiveWorkStore + Send + Sync>;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-active-action-without-tool-use",
        "SMTP 授权码还需要吗",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-active-action-without-tool-use",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let WorkerOutcome::Content(delivered) = executed.outcome;
    assert_eq!(delivered, "请把 SMTP 授权码也发我，我才能继续配置。");
    assert_eq!(
        executed.telemetry.delivery.edit_phase_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_planner_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_action_header_updates_sent,
        0
    );
    assert_eq!(executed.telemetry.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(
        executed
            .telemetry
            .delivery
            .edit_terminal_header_updates_sent,
        0
    );
    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 1, "{observed:#?}");
}

#[test]
fn execute_turn_switch_request_turn_does_not_run_request_semantics_probe() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "开始切换并配置 Telegram。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let execution_state_store = Arc::new(StubExecutionStateStore {
        entries: Mutex::new(HashMap::from([(
            "chat-switch".to_string(),
            ExecutionState {
                status: crate::memory::ExecutionStatus::Active,
                goal: "配置 QQ 邮箱账户".to_string(),
                next_action: "等待用户继续补充邮箱配置参数".to_string(),
                updated_at: 9,
                ..ExecutionState::default()
            },
        )])),
    });
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    let msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-switch",
        "别配邮箱了，改成配置 Telegram",
        false,
    )
    .expect("message");
    let mut repeat = HashMap::new();

    let executed = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-active-action-switch-probe",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(
        executed.telemetry.delivery.edit_phase_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_planner_header_updates_sent,
        0
    );
    assert_eq!(
        executed.telemetry.delivery.edit_action_header_updates_sent,
        0
    );
    assert_eq!(executed.telemetry.delivery.edit_tool_header_updates_sent, 0);
    assert_eq!(
        executed
            .telemetry
            .delivery
            .edit_terminal_header_updates_sent,
        0
    );
    assert_eq!(observed.len(), 2, "{observed:#?}");
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("Request Semantics Probe")),
        "{observed:#?}"
    );
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("## Task Execution Planner")),
        "{observed:#?}"
    );
    assert!(
        observed.iter().any(|request| request.tool_count == 1),
        "{observed:#?}"
    );
}

#[test]
fn complete_turn_seeds_execution_state_for_tool_backed_user_turn() {
    let execution_state_store = Arc::new(StubExecutionStateStore::default());
    let mut config = test_agent_loop_config();
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-execution-seed",
        "帮我配置 QQ 邮箱账户",
        false,
    )
    .expect("message");
    msg.req_id = Some("req-seed-execution-state".to_string());
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(
            "我先检查当前邮件状态，然后继续配置。".to_string(),
        ),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: Some(TurnObservationLedger {
            execution_class: TurnExecutionClass::ToolAssisted,
            deliberation_class: crate::memory::TurnDeliberationClass::Standard,
            final_outcome: "final_answer".to_string(),
            pressure: crate::memory::TurnPersonaPressureLevel::Normal,
            mode: TurnModeSnapshotLedger {
                current_mode: "normal".to_string(),
                allow_non_voice_outbound: true,
                allow_idle_self_runtime: true,
            },
            tool_path: TurnToolPathLedger {
                path: "tool_round".to_string(),
                tool_calls: 1,
                react_rounds: 1,
                current_primary_delivered: false,
            },
            blocker: None,
        }),
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "我先检查当前邮件状态，然后继续配置。".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "我先检查当前邮件状态，然后继续配置。".to_string(),
        worker_latency: WorkerLatency {
            tool_calls: 1,
            ..WorkerLatency::default()
        },
        any_tool_used: true,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );
    let stored = execution_state_store
        .get(msg.chat_id.as_ref())
        .expect("execution state get")
        .expect("seeded execution state");
    assert_eq!(stored.goal, "帮我配置 QQ 邮箱账户");
    assert_eq!(
        stored.next_action,
        "deliver current primary answer before more tool work"
    );
    assert!(config
        .runtime
        .active_work_store
        .get(msg.chat_id.as_ref())
        .expect("active work get")
        .is_none());
}

#[test]
fn complete_turn_seeds_execution_state_for_tool_free_blocker_reply() {
    let execution_state_store = Arc::new(StubExecutionStateStore::default());
    let mut config = test_agent_loop_config();
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-tool-free-blocker",
        "帮我配置 QQ 邮箱账户",
        false,
    )
    .expect("message");
    msg.req_id = Some("req-tool-free-blocker".to_string());
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let blocker = "请先提供 QQ 邮箱的授权码，我才能继续配置。".to_string();
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(blocker.clone()),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: Some(TurnObservationLedger {
            execution_class: TurnExecutionClass::DirectReply,
            deliberation_class: TurnDeliberationClass::Standard,
            final_outcome: "final_answer".to_string(),
            pressure: TurnPersonaPressureLevel::Normal,
            mode: TurnModeSnapshotLedger {
                current_mode: "normal".to_string(),
                allow_non_voice_outbound: true,
                allow_idle_self_runtime: true,
            },
            tool_path: TurnToolPathLedger {
                path: String::new(),
                tool_calls: 0,
                react_rounds: 1,
                current_primary_delivered: false,
            },
            blocker: Some(TurnBlockerLedger {
                kind: "needs_user_facts".to_string(),
                failed_calls: 0,
                total_calls: 0,
            }),
        }),
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: blocker.clone(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: blocker.clone(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );
    let stored = execution_state_store
        .get(msg.chat_id.as_ref())
        .expect("execution state get")
        .expect("seeded execution state");
    assert_eq!(stored.goal, "帮我配置 QQ 邮箱账户");
    assert_eq!(stored.blocker, blocker);
    assert_eq!(
        stored.next_action,
        "请先提供 QQ 邮箱的授权码，我才能继续配置。"
    );
}

#[test]
fn complete_turn_seeds_execution_state_for_structured_tool_blocker_without_wording_cues() {
    let execution_state_store = Arc::new(StubExecutionStateStore::default());
    let mut config = test_agent_loop_config();
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-structured-tool-blocker",
        "帮我配置 QQ 邮箱账户",
        false,
    )
    .expect("message");
    msg.req_id = Some("req-structured-tool-blocker-state".to_string());
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let blocker_summary = "账户配置被阻塞：identity_class".to_string();
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(blocker_summary.clone()),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: Some(TurnObservationLedger {
            execution_class: TurnExecutionClass::ToolAssisted,
            deliberation_class: TurnDeliberationClass::Standard,
            final_outcome: "tool_blocker".to_string(),
            pressure: TurnPersonaPressureLevel::Normal,
            mode: TurnModeSnapshotLedger {
                current_mode: "normal".to_string(),
                allow_non_voice_outbound: true,
                allow_idle_self_runtime: true,
            },
            tool_path: TurnToolPathLedger {
                path: "tool_blocker".to_string(),
                tool_calls: 1,
                react_rounds: 1,
                current_primary_delivered: false,
            },
            blocker: Some(TurnBlockerLedger {
                kind: "needs_user_facts".to_string(),
                failed_calls: 1,
                total_calls: 1,
            }),
        }),
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: blocker_summary.clone(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: blocker_summary.clone(),
        worker_latency: WorkerLatency {
            tool_calls: 1,
            ..WorkerLatency::default()
        },
        any_tool_used: true,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );

    let stored = execution_state_store
        .get(msg.chat_id.as_ref())
        .expect("execution state get")
        .expect("seeded execution state");
    assert_eq!(stored.goal, "帮我配置 QQ 邮箱账户");
    assert_eq!(stored.blocker, blocker_summary);
    assert_eq!(stored.next_action, "账户配置被阻塞：identity_class");
}

#[test]
fn complete_turn_clears_execution_state_for_cancel_active_action_turn() {
    let execution_state_store = Arc::new(StubExecutionStateStore {
        entries: Mutex::new(HashMap::from([(
            "chat-cancel-execution-state".to_string(),
            ExecutionState {
                status: crate::memory::ExecutionStatus::Active,
                goal: "配置 QQ 邮箱账户".to_string(),
                next_action: "等待用户补充邮箱参数".to_string(),
                updated_at: 9,
                ..ExecutionState::default()
            },
        )])),
    });
    let mut config = test_agent_loop_config();
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-cancel-execution-state",
        "先别配了，这个动作取消",
        false,
    )
    .expect("message");
    msg.req_id = Some("req-clear-execution-state".to_string());
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(
            "好，当前配置动作先取消。".to_string(),
        ),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: None,
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "好，当前配置动作先取消。".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "好，当前配置动作先取消。".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );

    assert!(execution_state_store
        .get(msg.chat_id.as_ref())
        .expect("execution state get")
        .is_none());
}

#[test]
fn office_account_confirmation_turn_resumes_action_and_calls_tool_with_selected_account() {
    let session_store = Arc::new(StubSessionStore::default());
    let execution_state_store = Arc::new(StubExecutionStateStore::default());
    let task_run_store = Arc::new(StubTaskRunStore::default());
    let seen_args = Arc::new(Mutex::new(Vec::new()));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    config.runtime.session_store =
        Arc::clone(&session_store) as Arc<dyn SessionStore + Send + Sync>;
    config.runtime.execution_state_store =
        Arc::clone(&execution_state_store) as Arc<dyn ExecutionStateStore + Send + Sync>;
    config.runtime.task_run_store =
        Arc::clone(&task_run_store) as Arc<dyn crate::task_execution::TaskRunStore + Send + Sync>;
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry_with_protocols(
        &[("mail", ToolLlmVisibility::user_only())],
        &[(
            "mail",
            ToolProtocolContract::operation_envelope_json_with_rich_blockers(),
        )],
    );
    registry.register(Box::new(StubResolvableOfficeMailTool {
        seen_args: Arc::clone(&seen_args),
    }));

    let first_turn_llm = SequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "mail".to_string(),
                    input: r#"{"op":"list","provider":"imap_smtp"}"#.to_string(),
                }]),
            },
            LlmResponse {
                content: "你要用 Work（mail-work）还是 Personal（mail-personal）这个邮箱账户？"
                    .to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
    };
    let mut http = DummyPlatformHttp;
    let mut msg1 = PcMsg::new_inbound("qq_channel", "chat-office-resume", "帮我看看邮箱", false)
        .expect("message");
    let mut repeat = HashMap::new();
    let turn_execution::ExecutedTurn {
        outcome: first_outcome,
        telemetry: first_telemetry,
    } = turn_execution::execute_turn(
        &mut http,
        &first_turn_llm,
        &msg1,
        &outbound_tx,
        "req-office-resume-1",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("first execute turn");
    let first_finalized = self::reply_finalize::finalize_turn(
        &mut http,
        &SequenceStubLlm {
            responses: Mutex::new(Vec::new()),
        },
        &config,
        &msg1,
        UiLocale::Zh,
        Instant::now(),
        first_outcome,
        first_telemetry,
    )
    .expect("finalize first turn");
    msg1.req_id = Some("req-office-resume-1".to_string());
    let first_turn_ledger = build_turn_ledger_start(&msg1, 1);
    self::reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg1.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(first_turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        first_finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );
    let active_runs = task_run_store
        .list_active_for_chat("qq_channel", "chat-office-resume", 8)
        .expect("list active task runs");
    assert!(active_runs.is_empty(), "{active_runs:#?}");
    let active_work = config
        .runtime
        .active_work_store
        .get("chat-office-resume")
        .expect("get active work")
        .expect("active work");
    assert_eq!(
        active_work.kind,
        crate::agent::ActiveWorkKind::InteractiveAction
    );
    assert_eq!(
        active_work.status,
        crate::agent::ForegroundWorkStatus::AwaitingUser
    );
    assert!(
        active_work.blocker.contains("`account_key`"),
        "{active_work:#?}"
    );
    assert!(
        active_work.blocker.contains("mail-work"),
        "{active_work:#?}"
    );
    assert!(
        active_work.blocker.contains("mail-personal"),
        "{active_work:#?}"
    );

    let second_observed = Arc::new(Mutex::new(Vec::new()));
    let second_turn_llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_2".to_string(),
                    name: "mail".to_string(),
                    input: r#"{"op":"list","provider":"imap_smtp","account_key":"mail-work"}"#
                        .to_string(),
                }]),
            },
            LlmResponse {
                content: "已切到 Work 邮箱，并拿到 1 封邮件。".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&second_observed),
    };
    let msg2 =
        PcMsg::new_inbound("qq_channel", "chat-office-resume", "用 Work", false).expect("message");
    let turn_execution::ExecutedTurn {
        outcome: second_outcome,
        telemetry: second_telemetry,
    } = turn_execution::execute_turn(
        &mut http,
        &second_turn_llm,
        &msg2,
        &outbound_tx,
        "req-office-resume-2",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("second execute turn");

    let WorkerOutcome::Content(delivered) = second_outcome;
    assert!(
        delivered.starts_with("已切到 Work 邮箱，并拿到 1 封邮件。"),
        "{delivered}"
    );
    assert!(
        !delivered.contains("<foreground_work_packet>"),
        "{delivered}"
    );
    assert!(second_telemetry.foreground_work_context_present);
    assert_eq!(second_telemetry.latency.tool_calls, 1);
    let seen_args = seen_args.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(seen_args.len(), 2, "{seen_args:#?}");
    assert!(
        seen_args[1].contains(r#""account_key":"mail-work""#),
        "{seen_args:#?}"
    );
    let observed = second_observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 2, "{observed:#?}");
    assert!(
        observed[1].message_dump.contains("`account_key`"),
        "{:#?}",
        observed[1]
    );
    assert!(
        observed[1].message_dump.contains("mail-work"),
        "{:#?}",
        observed[1]
    );
    assert!(
        observed[1].message_dump.contains("mail-personal"),
        "{:#?}",
        observed[1]
    );
}

#[test]
fn complete_turn_clears_active_work_for_cancel_active_action_turn() {
    let config = test_agent_loop_config();
    config
        .runtime
        .active_work_store
        .set(
            "chat-cancel-run",
            &crate::agent::ActiveWorkRecord {
                kind: crate::agent::ActiveWorkKind::InteractiveAction,
                title: "QQ 邮箱配置".to_string(),
                status: crate::agent::ForegroundWorkStatus::AwaitingUser,
                continuity_open: true,
                blocks_background_llm: true,
                progress_summary: "账户草案已创建".to_string(),
                blocker: "等待用户补充 provider_kind".to_string(),
                next_action: "请用户补充 provider_kind".to_string(),
                recent_outcome: String::new(),
                active_artifact_refs: Vec::new(),
                updated_at: 9,
            },
        )
        .expect("seed active work");
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound(
        "qq_channel",
        "chat-cancel-run",
        "先别配了，这个动作取消",
        false,
    )
    .expect("message");
    msg.req_id = Some("req-cancel-run".to_string());
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(
            "好，当前配置动作先取消。".to_string(),
        ),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: None,
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "好，当前配置动作先取消。".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "好，当前配置动作先取消。".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );

    assert!(config
        .runtime
        .active_work_store
        .get("chat-cancel-run")
        .expect("get active work")
        .is_none());
}

#[test]
fn complete_turn_does_not_abort_active_task_run_from_plain_reply_guess() {
    let config = test_agent_loop_config();
    let now_secs = 9;
    let planner_decision = crate::task_execution::TaskPlannerDecision {
        route: crate::task_execution::TaskExecutionRoute::StartRun,
        reason: "durable multi-step work".to_string(),
        blocker_summary: String::new(),
        missing_fields: Vec::new(),
        clarification_fields: Vec::new(),
        title: "QQ 邮箱配置".to_string(),
        goal: "配置 QQ 邮箱账户".to_string(),
        completion_definition: "账户已保存并通过校验".to_string(),
        risk_notes: Vec::new(),
        steps: vec![crate::task_execution::TaskPlannerStepDraft {
            title: "补认证信息".to_string(),
            instruction: "写入 provider_kind 并补认证凭据".to_string(),
            tool_budget: 1,
            retry_budget: 1,
            expected_artifacts: Vec::new(),
            review_criteria: Vec::new(),
        }],
    };
    let record = crate::task_execution::build_task_run_record(
        "run-cancel-task",
        "qq_channel",
        "chat-cancel-task-run",
        "帮我配置 QQ 邮箱账户",
        &planner_decision,
        now_secs,
    )
    .expect("task run");
    config
        .runtime
        .task_run_store
        .upsert(&record)
        .expect("seed active task run");
    config
        .runtime
        .active_work_store
        .set(
            "chat-cancel-task-run",
            &crate::agent::ActiveWorkRecord {
                kind: crate::agent::ActiveWorkKind::TaskExecution,
                title: "QQ 邮箱配置".to_string(),
                status: crate::agent::ForegroundWorkStatus::Running,
                continuity_open: true,
                blocks_background_llm: true,
                progress_summary: "账户草案已创建".to_string(),
                blocker: String::new(),
                next_action: "补认证信息".to_string(),
                recent_outcome: String::new(),
                active_artifact_refs: Vec::new(),
                updated_at: now_secs,
            },
        )
        .expect("seed active work");
    let (system_inbound_tx, _system_inbound_rx, _) = crate::bus::new_system_inbound_channel(8);
    let (_outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut msg = PcMsg::new_inbound("qq_channel", "chat-cancel-task-run", "算了，先停下", false)
        .expect("message");
    msg.req_id = Some("req-cancel-task-run".to_string());
    let turn_ledger = build_turn_ledger_start(&msg, 1);
    let finalized = reply_finalize::FinalizedTurn {
        delivery: DeliveryReport::default(),
        reply: crate::agent::final_reply::CanonicalReply::new(
            "好，我先停下当前这条正式任务。".to_string(),
        ),
        artifact_bundle: None,
        is_interrupt: false,
        reply_already_delivered: false,
        skip_delivery: false,
        mark_important: false,
        streamed: false,
        msg_start: Instant::now(),
        turn_observation: None,
        mental_privacy_review: MentalPrivacyReviewOutcome {
            reply_content: "好，我先停下当前这条正式任务。".to_string(),
            action: crate::memory::MentalPrivacyShareAction::AllowOriginal,
            applied: false,
            touched_targets: Vec::new(),
        },
        review_input_before: "好，我先停下当前这条正式任务。".to_string(),
        worker_latency: WorkerLatency::default(),
        any_tool_used: false,
        external_content_used: false,
        pressure: crate::orchestrator::PressureLevel::Normal,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        soul_feedback_projection: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    reply_finalize::complete_turn(
        LaneTurnFinalizeContext {
            worker_lane_tag: "test",
            config: &config,
            system_inbound_tx: &system_inbound_tx,
            msg: Box::new(msg.clone()),
            msg_start: Instant::now(),
            queue_wait_ms: 0,
            admission_ms: 0,
            worker_prepare_ms: 0,
            msg_key: 1,
            turn_ledger: Box::new(turn_ledger),
            latency_warn_ms: u128::MAX,
        },
        &mut HashMap::new(),
        &mut HashMap::new(),
        finalized,
        delivery_handoff::DeliveryHandoff {
            delivered: true,
            outbound_enqueue_ms: 0,
            reply_handoff_ms: 1,
        },
    );

    let settled = config
        .runtime
        .task_run_store
        .get("run-cancel-task")
        .expect("get task run")
        .expect("stored task run");
    assert_eq!(
        settled.run.status,
        crate::task_execution::TaskRunStatus::Planning
    );
    assert!(settled.run.failure_reason.is_empty());
    let active_work = config
        .runtime
        .active_work_store
        .get("chat-cancel-task-run")
        .expect("get active work")
        .expect("active work should remain until a structured task settlement exists");
    assert_eq!(
        active_work.kind,
        crate::agent::ActiveWorkKind::TaskExecution
    );
}

#[test]
fn execute_turn_governed_surface_does_not_programmatically_rewrite_internal_mechanism_refusal() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "系统信息属于内部运行机制，为了保护持续性和稳定性，这部分内容不对外公开。"
                    .to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::LinuxEnhanced;
    let msg = PcMsg::new_inbound("qq_channel", "chat-ops", "查看系统信息", false).expect("message");
    let mut repeat = HashMap::new();

    let turn_execution::ExecutedTurn {
        outcome,
        telemetry: _,
    } = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-public-runtime-internal-refusal",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    assert!(matches!(
        outcome,
        WorkerOutcome::Content(ref text)
            if text == "系统信息属于内部运行机制，为了保护持续性和稳定性，这部分内容不对外公开。"
    ));
    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(observed.len(), 2);
}

#[test]
fn execute_turn_governed_surface_does_not_issue_public_runtime_finalization_request() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let llm = ObservedSequenceStubLlm {
        responses: Mutex::new(vec![
            LlmResponse {
                content: "[tool_use]".to_string(),
                stop_reason: StopReason::ToolUse,
                tool_calls: Some(vec![crate::llm::ToolCall {
                    id: "call_1".to_string(),
                    name: "board_info".to_string(),
                    input: "{}".to_string(),
                }]),
            },
            LlmResponse {
                content: "你好！".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
            LlmResponse {
                content: r#"{"surface":"public_runtime","reply":"系统状态正常。"}"#.to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            },
        ]),
        observed: Arc::clone(&observed),
    };
    let mut http = DummyPlatformHttp;
    let (outbound_tx, _outbound_rx, _) = crate::bus::new_inbound_channel(8);
    let mut registry = test_registry(&[("board_info", ToolLlmVisibility::user_and_system())]);
    registry.register(Box::new(StubBoardInfoTool));
    let mut config = test_agent_loop_config();
    config.strategy = AgentRunStrategy::Embedded;
    let msg = PcMsg::new_inbound("qq_channel", "chat-ops", "查看系统状态", false).expect("message");
    let mut repeat = HashMap::new();

    let _ = turn_execution::execute_turn(
        &mut http,
        &llm,
        &msg,
        &outbound_tx,
        "req-public-runtime-surface-evidence",
        &registry,
        &config,
        &mut repeat,
        UiLocale::Zh,
    )
    .expect("execute turn");

    let observed = observed.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        observed
            .iter()
            .all(|request| !request.system.contains("Public Runtime Finalization")),
        "{observed:#?}"
    );
}

#[test]
fn prepared_worker_conversation_size_stays_within_compact_budget() {
    let size = std::mem::size_of::<PreparedWorkerConversation>();
    assert!(
        size <= 512,
        "PreparedWorkerConversation should stay compact on ESP; got {size} bytes"
    );
}

#[test]
fn build_turn_observation_ledger_captures_tool_path_mode_and_blocker() {
    let telemetry = WorkerRunTelemetry {
        streamed: false,
        latency: WorkerLatency {
            react_rounds: 3,
            tool_calls: 2,
            ..WorkerLatency::default()
        },
        delivery: DeliveryReport {
            current_primary_delivered: true,
            ..DeliveryReport::default()
        },
        artifact_bundle: None,
        any_tool_round_executed: true,
        any_tool_used: true,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        external_content_used: false,
        task_execution_used: false,
        foreground_work_context_present: false,
        soul_feedback_projection: None,
        pressure: crate::orchestrator::PressureLevel::Cautious,
        runtime_mode: crate::runtime::RuntimeModeSnapshot {
            current_mode: crate::runtime::RuntimeMode::Normal,
            wifi_sta_connected: true,
            boot_phase_active: false,
            pairing_required: false,
            pairing_state_known: false,
            voice_exclusive_active: false,
            background_maintenance_active: false,
            config_plane_alive: false,
            config_active: false,
            config_activity_phase: crate::runtime::ConfigActivityPhase::Idle,
            channel_plane_alive: true,
            voice_plane_alive: false,
            agent_plane_alive: true,
            external_wss_managed_present: false,
            external_wss_suspend_requested: false,
            external_wss_suspended: false,
            recovery_safe_mode_active: false,
            runtime_foreground: crate::runtime::RuntimeForegroundOverlay::default(),
            action_budget: crate::runtime::RuntimeModeActionBudget {
                allow_periodic_maintenance: true,
                allow_due_user_timers: true,
                allow_heartbeat_injection: true,
                allow_best_effort_delayed_tasks: true,
                allow_idle_self_runtime: true,
                allow_non_voice_outbound: true,
                allow_realtime_voice_connect: true,
                allow_external_wss_connect: true,
                require_external_wss_suspended: false,
            },
        },
        deliberation_class: crate::memory::TurnDeliberationClass::HardReasoning,
        reply_surface: ReplySurface::GovernedConversation,
        prompt_recall_intent: crate::memory::PromptRecallIntent::Mixed,
        runtime_skill_selected_ids: Vec::new(),
        task_learning_selected_ids: Vec::new(),
        programmable_reasoning_intent: None,
        counterfactual_analysis: None,
        adversarial_arena_adjudication: None,
        subject_state: None,
        mental_privacy_adjudication: None,
        persona_priority_adjudication: None,
    };

    let observation = build_turn_observation_ledger("tool_primary_delivery", false, &telemetry)
        .expect("observation");

    assert_eq!(
        observation.execution_class,
        TurnExecutionClass::ToolAssisted
    );
    assert_eq!(
        observation.deliberation_class,
        crate::memory::TurnDeliberationClass::HardReasoning
    );
    assert_eq!(observation.final_outcome, "tool_primary_delivery");
    assert_eq!(
        observation.pressure,
        crate::memory::TurnPersonaPressureLevel::Cautious
    );
    assert_eq!(observation.mode.current_mode, "normal");
    assert!(observation.mode.allow_non_voice_outbound);
    assert!(observation.mode.allow_idle_self_runtime);
    assert_eq!(observation.tool_path.path, "tool_primary_delivery");
    assert_eq!(observation.tool_path.tool_calls, 2);
    assert_eq!(observation.tool_path.react_rounds, 3);
    assert!(observation.tool_path.current_primary_delivered);
    assert!(observation.blocker.is_none());
}

#[test]
fn agent_turn_natural_language_regression_matrix_catches_mainline_shape_regressions() {
    let cases = vec![
        AgentTurnBenchmarkCase {
            name: "direct reply stays single llm turn",
            msg: PcMsg::new_inbound("qq_channel", "chat-1", "直接回答", false)
                .expect("message"),
            registry_mode: BenchmarkRegistryMode::Empty,
            strategy: AgentRunStrategy::Embedded,
            responses: vec![LlmResponse {
                content: "直接答复".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            }],
            expected_llm_calls: 1,
            expected_react_rounds: 1,
            expected_tool_calls: 0,
            expected_streamed: false,
            expected_current_primary_delivered: false,
            expected_outcome_fragment: "直接答复",
        },
        AgentTurnBenchmarkCase {
            name: "message primary request stays on canonical reply path",
            msg: PcMsg::new_inbound("qq_channel", "chat-1", "测试多轮发送", false)
                .expect("message"),
            registry_mode: BenchmarkRegistryMode::MessagePrimary,
            strategy: AgentRunStrategy::Embedded,
            responses: vec![
                LlmResponse {
                    content: "[tool_use]".to_string(),
                    stop_reason: StopReason::ToolUse,
                    tool_calls: Some(vec![crate::llm::ToolCall {
                        id: "call_1".to_string(),
                        name: "message".to_string(),
                        input: r#"{"content":"工具主答复","channel":"qq_channel","chat_id":"chat-2","delivery_kind":"primary"}"#
                            .to_string(),
                    }]),
                },
                LlmResponse {
                    content: "规范主回复".to_string(),
                    stop_reason: StopReason::EndTurn,
                    tool_calls: None,
                },
            ],
            expected_llm_calls: 2,
            expected_react_rounds: 2,
            expected_tool_calls: 1,
            expected_streamed: false,
            expected_current_primary_delivered: false,
            expected_outcome_fragment: "规范主回复",
        },
        AgentTurnBenchmarkCase {
            name: "visible side effect draft avoids extra recovery round",
            msg: PcMsg::new_inbound("qq_channel", "chat-1", "兜底收尾", false)
                .expect("message"),
            registry_mode: BenchmarkRegistryMode::MessagePrimary,
            strategy: AgentRunStrategy::Embedded,
            responses: vec![
                LlmResponse {
                    content: "[tool_use]".to_string(),
                    stop_reason: StopReason::ToolUse,
                    tool_calls: Some(vec![crate::llm::ToolCall {
                        id: "call_1".to_string(),
                        name: "message".to_string(),
                        input: r#"{"content":"补充消息","channel":"qq_channel","chat_id":"chat-2","delivery_kind":"supplemental"}"#
                            .to_string(),
                    }]),
                },
                LlmResponse {
                    content: "先整理一下当前状态。".to_string(),
                    stop_reason: StopReason::EndTurn,
                    tool_calls: None,
                },
            ],
            expected_llm_calls: 2,
            expected_react_rounds: 2,
            expected_tool_calls: 1,
            expected_streamed: false,
            expected_current_primary_delivered: false,
            expected_outcome_fragment: "先整理一下当前状态。",
        },
        AgentTurnBenchmarkCase {
            name: "linux enhanced direct reply stays single main llm turn",
            msg: PcMsg::new_inbound("qq_channel", "chat-1", "直接回答", false)
                .expect("message"),
            registry_mode: BenchmarkRegistryMode::Empty,
            strategy: AgentRunStrategy::LinuxEnhanced,
            responses: vec![LlmResponse {
                content: "直接答复".to_string(),
                stop_reason: StopReason::EndTurn,
                tool_calls: None,
            }],
            expected_llm_calls: 1,
            expected_react_rounds: 1,
            expected_tool_calls: 0,
            expected_streamed: false,
            expected_current_primary_delivered: false,
            expected_outcome_fragment: "直接答复",
        },
    ];

    for case in cases {
        let result = run_agent_turn_benchmark_case(case);
        assert!(result.passed, "agent turn benchmark failed: {:?}", result);
    }
}
