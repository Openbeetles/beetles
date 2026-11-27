//! Agent ReAct 循环：入站一条 → context → chat（含 tool_use 多轮）→ 会话持久化 → 出站一条。
//! 仅依赖 trait；HTTP/Tool 由 main 注入同一实现（如 EspHttpClient）。
#![allow(clippy::too_many_arguments)]

mod background_jobs;
mod delivery_handoff;
mod detached_scheduler;
mod driver;
mod harness_bridge;
mod ingress_admission;
mod reply_finalize;
mod task_execution;
mod task_execution_support;
mod tool_results_format;
mod tool_round;
mod turn_execution;
mod turn_finalize;
mod turn_prepare;
mod turn_types;
mod worker_context_stages;
mod worker_error;
mod worker_governance;

use super::delivery::{DeliveryReport, DeliverySession, ToolIntentDelivery};
use super::reasoning_intent::ProgrammableReasoningIntent;
use super::reply_surface::ReplySurface;
use super::request_plan::AgentRequestPlan;
use super::request_semantics::RequestSemantics;
use super::soul_feedback::{build_turn_soul_feedback_ledger, SoulFeedbackProjection};
use super::strategy::AgentRunStrategy;
use super::subject_state::{
    build_turn_subject_state_ledger, compile_subject_state, render_subject_state_block,
    SubjectState, SubjectStateCompileInput,
};
use super::tool_outcome::{
    classify_tool_error, denied_tool_assessment, unavailable_tool_assessment,
};
use super::StreamEditor;
use crate::agent::context::{
    build_context, estimate_post_memory_system_tail_len, PostMemoryTailParams, RuntimeContext,
};
use crate::bus::{
    InboundRx, IngressKind, OutboundKind, OutboundTx, PcMsg, SystemInboundTx, UserInboundRx,
    UserInboundTx, MAX_CONTENT_LEN,
};
use crate::constants::{
    AGENT_MARKER_MARK_IMPORTANT, AGENT_MARKER_SIGNAL_COMFORT, AGENT_RETRY_BASE_MS,
    AGENT_RETRY_MAX_MS, INBOUND_RECV_TIMEOUT_SECS, MAX_DEFER_RETRIES,
    MAX_TOOL_RESULTS_USER_MESSAGE_LEN,
};
use crate::error::Result;
use crate::i18n::{tr, Locale as UiLocale, Message as UiMessage};
use crate::llm::{LlmClient, Message, StopReason, ToolChoicePolicy};
use crate::memory::{
    board_subject_scope_id, build_turn_ledger_start, build_turn_persona_disclosure_ledger,
    build_turn_persona_priority_ledger, compute_core_revision_governance_digest,
    load_prompt_memory_context, load_recent_persona_evidence, memory_policy,
    normalize_turn_observation_text, normalize_turn_persona_scope, normalize_turn_persona_targets,
    normalize_turn_preview, normalize_turn_reason, recall_long_term_memory_block,
    render_core_revision_governance_block, render_recent_persona_evidence_block,
    run_long_term_memory_refresh, run_mental_privacy_disclosure_adjudication,
    run_mental_privacy_review, run_post_reply_memory_maintenance, run_self_runtime,
    LongTermMemoryRefreshContext, LongTermMemoryRefreshOutcome,
    LongTermMemoryRefreshRequestOutcome, MentalPrivacyDisclosureAdjudicationContext,
    MentalPrivacyDisclosureAdjudicationInput, MentalPrivacyReviewContext, MentalPrivacyReviewInput,
    MentalPrivacyReviewOutcome, PersonaPriorityAdjudication, PersonaPriorityAdjudicationInput,
    PersonaPriorityGrounding, PersonaPriorityRuntimeState, PostReplyMemoryMaintenanceContext,
    PostReplyMemoryMaintenanceInput, PromptMemoryContext, PromptMemoryContextParams,
    PromptRuntimeCarry, SelfRuntimeContext, SessionMessage, SessionSummaryRefreshOutcome,
    TurnBlockerLedger, TurnDeliveryLedger, TurnExecutionClass, TurnLedger, TurnLedgerStatus,
    TurnLedgerStore, TurnModeSnapshotLedger, TurnObservationLedger, TurnPersonaLedger,
    TurnPersonaReviewLedger, TurnToolPathLedger,
};
use crate::metrics;
use crate::orchestrator::admission::{LlmDecision, ToolDecision};
use crate::runtime::system_work::{
    classify_system_work, CHANNEL_CRON, CHANNEL_DETACHED_WORK_WAKE, CHANNEL_IDLE_MEMORY_FORGE,
    CHANNEL_LONG_TERM_MEMORY_REFRESH, CHANNEL_OPERATOR_MAINTENANCE, CHANNEL_POST_REPLY_MAINTENANCE,
    CHANNEL_SELF_RUNTIME,
};
use crate::state;
use crate::task_execution::{
    active_task_run_for_chat, apply_revised_remaining_steps, build_task_learning_records,
    build_task_run_record, next_ledger_sequence, normalize_task_planner_decision,
    normalize_task_review_outcome, summarize_task_artifact_content, TaskArtifact, TaskArtifactKind,
    TaskArtifactRecord, TaskExecutionLedgerEntry, TaskExecutionRoute, TaskLedgerKind,
    TaskPlannerDecision, TaskReviewDecision, TaskReviewOutcome, TaskRunRecord, TaskRunStatus,
    TaskStep, TaskStepStatus,
};
use crate::task_execution::{TaskArtifactStore, TaskExecutionLedgerStore, TaskRunStore};
use crate::tools::http_bridge::HttpClientToolContext;
use crate::tools::{ToolOutboundDeliveryKind, ToolOutboundIntent, ToolOutboundTarget};
use crate::util::{
    push_json_string_escaped, remove_substrings_all_trim, truncate_content_to_max,
    usize_to_decimal_buf,
};
use crate::PlatformHttpClient;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
#[cfg(test)]
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Arc;
use std::time::{Duration, Instant};

use self::background_jobs::run_background_job_with_accounting;
use self::delivery_handoff::deliver_turn;
use self::driver::{prepare_system_with_suffix, recv_next_agent_msg};
use self::ingress_admission::admit_turn;
use self::reply_finalize::{complete_turn_boxed, finalize_turn_boxed};
use self::task_execution::try_run_task_execution;
use self::turn_execution::execute_turn_boxed;
use self::turn_finalize::{persist_turn_continuity_evidence, persist_turn_ledger};
use self::worker_error::handle_worker_path_error;
use super::deliberation::{
    compile_turn_deliberation_gate, render_turn_deliberation_gate_block, TurnDeliberationGate,
    TurnDeliberationInput,
};

/// 最大 ReAct 轮数（含首轮 chat），防止无限 tool 循环。
const MAX_REACT_ROUNDS: usize = 10;
const MAX_TOOL_PROTOCOL_REPAIR_ATTEMPTS: u8 = 1;

/// 工具结果 user 消息前缀；与 `compact_early_tool_rounds` / 摘要逻辑一致。
const TOOL_RESULTS_PREFIX: &str = "Tool results:\n";
const MEMORY_GROUNDING_SUMMARY_PREVIEW_CHARS: usize = 160;
const MEMORY_GROUNDING_LONG_TERM_PREVIEW_CHARS: usize = 240;

/// ReAct 轮间保留完整内容的最近轮数（每轮 assistant + user 各 1 条 = 4 条）。
const REACT_FULL_ROUNDS_KEPT: usize = 2;
const REACT_FULL_MSGS_KEPT: usize = REACT_FULL_ROUNDS_KEPT * 2;

/// 早期轮次工具结果摘要：每条结果保留的首行预览字符数（UTF-8 安全截断）。
const TOOL_RESULT_PREVIEW_CHARS: usize = 80;
const TOOL_RESULT_TAIL_CHARS: usize = 24;
const TOOL_EVIDENCE_PREVIEW_CHARS: usize = 120;
const TOOL_EVIDENCE_TAIL_CHARS: usize = 32;
const MAX_TOOL_EVIDENCE_ITEMS: usize = 4;
const TOOL_RESULT_RAW_MIN_BYTES: usize = 1536;
const TOOL_EVIDENCE_RESERVED_BYTES: usize = 768;
const TOOL_MEMORY_GROUNDING_MAX_BYTES: usize = 384;
const TOOL_RESULTS_TRUNCATED_MARKER: &str = "\n[truncated]";
const ASSISTANT_COMPACT_PREVIEW_CHARS: usize = 160;
const ASSISTANT_COMPACT_TAIL_CHARS: usize = 48;
const POST_REPLY_MAINTENANCE_USER_PREVIEW_CHARS: usize = 512;
const POST_REPLY_MAINTENANCE_REPLY_PREVIEW_CHARS: usize = 768;
const POST_REPLY_MAINTENANCE_DELAY_MS: u64 = 1_500;
const TASK_EXECUTION_PLANNER_SYSTEM_SUFFIX: &str = "\n\n## Task Execution Planner\nDecide whether the latest user request should stay on the normal reply path, enter the formal task-execution path, or stop first for a structured workflow blocker. Return JSON only with fields: route, reason, blocker_summary, missing_fields, clarification_fields, title, goal, completion_definition, risk_notes, steps. route must be one of direct_reply, start_run, resume_run, needs_user_facts, needs_user_choice, needs_confirmation. When route is direct_reply, leave blocker_summary/missing_fields/clarification_fields/goal/completion_definition/steps empty. When route is a blocker route, explain the blocker in blocker_summary, fill missing_fields and clarification_fields as needed, and leave title/goal/completion_definition/steps empty. When route starts or resumes a run, steps must be an ordered array of 1-6 objects with title, instruction, tool_budget, retry_budget, expected_artifacts, review_criteria. clarification_fields is an array of objects with key, label, description, required, secret, multiple, options; each option has value and label. Do not answer the user. Do not call tools in this planner step.";
const TASK_EXECUTION_REVIEW_SYSTEM_SUFFIX: &str = "\n\n## Task Step Reviewer\nReview the just-finished task step and decide whether the run should pass the step, retry the same step, revise the remaining plan, abort the run, finish partially, or stop for a structured workflow blocker. Return JSON only with fields: decision, summary, blocker_summary, missing_fields, clarification_fields, artifact_summary, revised_steps, durable_facts, reusable_procedures, evidence_only, transient_artifact_ids. decision must be one of pass, retry_step, revise_plan, abort_run, partial_complete, needs_user_facts, needs_user_choice, needs_confirmation. Only provide revised_steps when decision is revise_plan. For blocker decisions, fill blocker_summary, missing_fields, and clarification_fields, and leave revised_steps empty. clarification_fields is an array of objects with key, label, description, required, secret, multiple, options; each option has value and label. durable_facts / reusable_procedures / evidence_only are arrays of objects with topic, summary, content, and optional memory_kind for durable_facts. durable_facts are only for canonical long-term facts that deserve governed shared memory. reusable_procedures are only for methods that might become runtime skills after repeated success. evidence_only is for supporting evidence that should enter archive but not canonical memory. transient_artifact_ids lists workspace artifact ids that should be pruned after review because they are low-value scratch output. Do not call tools in this review step.";
const TASK_EXECUTION_FINISHER_SYSTEM_SUFFIX: &str = "\n\n## Task Run Finisher\nUsing only the governed task workspace, completed step outputs, and current conclusions, write the final user-facing reply for this task run. Do not call tools. Do not output execution transcripts, internal step ids, or future-plan boilerplate. If the run is partial or blocked, say exactly what was completed and what remains blocked.";
const TASK_EXECUTION_MIN_CHARS: usize = 96;
const TASK_EXECUTION_MIN_LINES: usize = 3;
const TASK_EXECUTION_MIN_SEPARATORS: usize = 2;
const TASK_EXECUTION_ARTIFACT_PREVIEW_LIMIT: usize = 4;
const INGRESS_VISIBILITY_ACK_SETTLE_MS: u64 = 5;

/// 程序性会话摘要：单次轻量 LLM 调用的 system 提示。
/// 同一 chat_id 的 "low memory, defer" 日志最少间隔，避免刷屏。
const LOW_MEM_DEFER_LOG_INTERVAL: Duration = Duration::from_secs(60);

fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[allow(clippy::result_large_err)]
pub(super) fn try_send_inbound_msg(
    msg: PcMsg,
    user_inbound_tx: &UserInboundTx,
    system_inbound_tx: &SystemInboundTx,
) -> std::result::Result<(), std::sync::mpsc::TrySendError<PcMsg>> {
    match msg.ingress {
        IngressKind::User => {
            let source = msg
                .runtime_foreground_source()
                .unwrap_or(crate::runtime::RuntimeForegroundSource::ExternalUserMessage);
            user_inbound_tx.try_submit_user(msg, source)
        }
        IngressKind::System => system_inbound_tx.try_send(msg),
    }
}

use self::detached_scheduler::*;
use self::tool_results_format::*;
use self::turn_types::*;

fn outbound_provenance_value(value: &str) -> &str {
    if value.trim().is_empty() {
        "-"
    } else {
        value
    }
}

const PRIMARY_OUTBOUND_ENQUEUE_RETRY_DELAY_MS: u64 = 50;
const PRIMARY_OUTBOUND_ENQUEUE_LOG_EVERY: u32 = 20;

fn try_send_outbound(outbound_tx: &OutboundTx, msg: PcMsg, log_prefix: &str) -> bool {
    let req_id = msg.req_id.clone().unwrap_or_default();
    let channel = msg.channel.clone();
    let chat_id = msg.chat_id.clone();
    let source_transport = msg.source_transport;
    let platform_message_id = msg.platform_message_id.clone();
    let platform_event_id = msg.platform_event_id.clone();
    let inbound_dedup_key = msg.inbound_dedup_key.clone();
    let outbound_kind = msg.outbound_kind;
    let mut pending = msg;
    let mut full_attempts = 0u32;
    loop {
        match outbound_tx.try_send(pending) {
            Ok(()) => {
                metrics::record_message_out();
                if outbound_kind == OutboundKind::Primary {
                    log::info!(
                        "[agent] primary_delivery event=outbound_enqueued delivered=true req_id={} channel={} chat_id={}",
                        req_id,
                        channel,
                        chat_id
                    );
                } else if outbound_kind == OutboundKind::Visibility {
                    log::info!(
                        "[agent] foreground_ack event=visibility_enqueued before_llm=true req_id={} channel={} chat_id={}",
                        req_id,
                        channel,
                        chat_id
                    );
                }
                log::info!(
                    "[agent] {} outbound enqueued req_id={} channel={} chat_id={} transport={} platform_message_id={} platform_event_id={} dedup_key={}",
                    log_prefix,
                    req_id,
                    channel,
                    chat_id,
                    source_transport.as_str(),
                    outbound_provenance_value(&platform_message_id),
                    outbound_provenance_value(&platform_event_id),
                    outbound_provenance_value(&inbound_dedup_key)
                );
                return true;
            }
            Err(std::sync::mpsc::TrySendError::Full(msg))
                if !msg.outbound_kind.is_best_effort_delivery() =>
            {
                full_attempts = full_attempts.saturating_add(1);
                if full_attempts == 1
                    || full_attempts.is_multiple_of(PRIMARY_OUTBOUND_ENQUEUE_LOG_EVERY)
                {
                    log::warn!(
                        "[agent] {} outbound queue full for reliable delivery req_id={} channel={} chat_id={} outbound_kind={}, applying backpressure",
                        log_prefix,
                        req_id,
                        channel,
                        chat_id,
                        msg.outbound_kind.as_str()
                    );
                }
                crate::platform::task_wdt::feed_current_task();
                std::thread::sleep(std::time::Duration::from_millis(
                    PRIMARY_OUTBOUND_ENQUEUE_RETRY_DELAY_MS,
                ));
                crate::platform::task_wdt::feed_current_task();
                pending = msg;
            }
            Err(e) => {
                metrics::record_outbound_enqueue_fail();
                log::error!(
                    "[agent] {} outbound enqueue failed req_id={} channel={} chat_id={} transport={} platform_message_id={} platform_event_id={} dedup_key={}: {}",
                    log_prefix,
                    req_id,
                    channel,
                    chat_id,
                    source_transport.as_str(),
                    outbound_provenance_value(&platform_message_id),
                    outbound_provenance_value(&platform_event_id),
                    outbound_provenance_value(&inbound_dedup_key),
                    e
                );
                return false;
            }
        }
    }
}

enum GateResult {
    Proceed(Box<PcMsg>),
    Skipped,
}

#[cfg(any(target_arch = "xtensa", target_arch = "riscv32"))]
pub(super) fn log_user_turn_memory_checkpoint(stage: &'static str, msg: &PcMsg) {
    log_user_turn_memory_checkpoint_parts(stage, msg.ingress, &msg.channel, &msg.chat_id);
}

#[cfg(any(target_arch = "xtensa", target_arch = "riscv32"))]
pub(super) fn log_user_turn_memory_checkpoint_parts(
    stage: &'static str,
    ingress: IngressKind,
    channel: &str,
    chat_id: &str,
) {
    if ingress != IngressKind::User {
        return;
    }
    let snap = crate::orchestrator::memory_snapshot_live();
    crate::orchestrator::apply_memory_snapshot(snap);
    let pressure = crate::orchestrator::current_pressure();
    let tls_fragmentation = crate::orchestrator::current_tls_fragmentation_risk();
    log::info!(
        "[agent] turn memory checkpoint stage={} channel={} chat_id={} internal_free={} internal_min={} largest_block={} spiram_free={} spiram_min={} spiram_largest={} pressure={:?} tls_fragmentation={:?}",
        stage,
        channel,
        chat_id,
        snap.heap_free_internal,
        snap.heap_min_free_internal,
        snap.heap_largest_block,
        snap.heap_free_spiram,
        snap.heap_min_free_spiram,
        snap.heap_largest_block_spiram,
        pressure,
        tls_fragmentation
    );
}

#[cfg(not(any(target_arch = "xtensa", target_arch = "riscv32")))]
pub(super) fn log_user_turn_memory_checkpoint(_stage: &'static str, _msg: &PcMsg) {}

#[cfg(not(any(target_arch = "xtensa", target_arch = "riscv32")))]
pub(super) fn log_user_turn_memory_checkpoint_parts(
    _stage: &'static str,
    _ingress: IngressKind,
    _channel: &str,
    _chat_id: &str,
) {
}

#[allow(clippy::too_many_arguments)]
fn handle_llm_gate(
    mut msg: PcMsg,
    loc: UiLocale,
    msg_key: u64,
    user_inbound_tx: &UserInboundTx,
    system_inbound_tx: &SystemInboundTx,
    outbound_tx: &OutboundTx,
    config: &AgentLoopConfig,
    defer_tracker: &mut HashMap<u64, (u8, Instant)>,
    low_mem_defer_log: &mut Option<(Arc<str>, Instant)>,
) -> GateResult {
    crate::orchestrator::refresh_heap_if_stale();
    match crate::orchestrator::can_call_llm_for_channel_pub(&msg.channel) {
        LlmDecision::Proceed => GateResult::Proceed(Box::new(msg)),
        LlmDecision::RetryLater { delay_ms } => {
            background_jobs::handle_admission_defer(
                delay_ms,
                msg,
                msg_key,
                AdmissionDeferContext {
                    source: "llm-retry-later",
                    loc,
                    user_inbound_tx,
                    system_inbound_tx,
                    outbound_tx,
                    config,
                    defer_tracker,
                    low_mem_defer_log,
                },
            );
            GateResult::Skipped
        }
        LlmDecision::Degrade { reason } => {
            if msg.ingress == IngressKind::System {
                log::info!("[agent] system task degraded, retry later: {}", reason);
                msg.enqueue_ts_ms = now_unix_ms();
                if let Err(std::sync::mpsc::TrySendError::Full(m)) =
                    try_send_inbound_msg(msg, user_inbound_tx, system_inbound_tx)
                {
                    if let Err(error) = config.runtime.pending_retry_store.save_pending_retry(&m) {
                        metrics::record_error_by_stage(error.metrics_stage());
                        log::error!(
                            "[agent] system degrade pending_retry save failed chat_id={}: {}",
                            m.chat_id,
                            error
                        );
                    }
                }
            } else {
                log::info!("[agent] LLM degraded: {}", reason);
                match PcMsg::new_outbound_reply_to(&msg, tr(UiMessage::LowMemoryUserDefer, loc)) {
                    Ok(out) => {
                        let _ = try_send_outbound(outbound_tx, out, "llm-degrade");
                    }
                    Err(error) => {
                        metrics::record_error_by_stage(error.metrics_stage());
                        log::error!(
                            "[agent] failed to build llm-degrade reply channel={} chat_id={}: {}",
                            msg.channel,
                            msg.chat_id,
                            error
                        );
                    }
                }
            }
            GateResult::Skipped
        }
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn log_agent_latency_summary(
    worker_lane_tag: &str,
    req_id: &str,
    channel: &str,
    chat_id: &str,
    queue_wait_ms: u128,
    admission_ms: u128,
    worker_prepare_ms: u128,
    worker_latency: &WorkerLatency,
    llm_ms: u128,
    outbound_enqueue_ms: u128,
    reply_handoff_ms: u128,
    post_reply_ms: u128,
    total_ms: u128,
    streamed: bool,
    delivered: bool,
    latency_warn_ms: u128,
) {
    if total_ms >= latency_warn_ms {
        log::warn!(
            "[latency][agent:{}] req_id={} channel={} chat_id={} queue_wait_ms={} admission_ms={} worker_prepare_ms={} context_ms={} request_semantics_ms={} mental_privacy_review_ms={} llm_round_total_ms={} tool_exec_ms={} session_write_ms={} llm_ms={} outbound_enqueue_ms={} reply_handoff_ms={} post_reply_ms={} total_ms={} react_rounds={} tool_calls={} ttft_ms={} streamed={} delivered={} level=slow",
            worker_lane_tag,
            req_id,
            channel,
            chat_id,
            queue_wait_ms,
            admission_ms,
            worker_prepare_ms,
            worker_latency.context_ms,
            worker_latency.request_semantics_ms,
            worker_latency.mental_privacy_review_ms,
            worker_latency.llm_round_total_ms,
            worker_latency.tool_exec_ms,
            worker_latency.session_write_ms,
            llm_ms,
            outbound_enqueue_ms,
            reply_handoff_ms,
            post_reply_ms,
            total_ms,
            worker_latency.react_rounds,
            worker_latency.tool_calls,
            worker_latency.ttft_ms.unwrap_or(0),
            streamed,
            delivered
        );
    } else {
        log::info!(
            "[latency][agent:{}] req_id={} channel={} chat_id={} queue_wait_ms={} admission_ms={} worker_prepare_ms={} context_ms={} request_semantics_ms={} mental_privacy_review_ms={} llm_round_total_ms={} tool_exec_ms={} session_write_ms={} llm_ms={} outbound_enqueue_ms={} reply_handoff_ms={} post_reply_ms={} total_ms={} react_rounds={} tool_calls={} ttft_ms={} streamed={} delivered={}",
            worker_lane_tag,
            req_id,
            channel,
            chat_id,
            queue_wait_ms,
            admission_ms,
            worker_prepare_ms,
            worker_latency.context_ms,
            worker_latency.request_semantics_ms,
            worker_latency.mental_privacy_review_ms,
            worker_latency.llm_round_total_ms,
            worker_latency.tool_exec_ms,
            worker_latency.session_write_ms,
            llm_ms,
            outbound_enqueue_ms,
            reply_handoff_ms,
            post_reply_ms,
            total_ms,
            worker_latency.react_rounds,
            worker_latency.tool_calls,
            worker_latency.ttft_ms.unwrap_or(0),
            streamed,
            delivered
        );
    }
}

struct LaneTurnFinalizeContext<'a> {
    worker_lane_tag: &'a str,
    config: &'a AgentLoopConfig,
    system_inbound_tx: &'a SystemInboundTx,
    msg: Box<PcMsg>,
    msg_start: Instant,
    queue_wait_ms: u128,
    admission_ms: u128,
    worker_prepare_ms: u128,
    msg_key: u64,
    turn_ledger: Box<TurnLedger>,
    latency_warn_ms: u128,
}

struct AdmissionDeferContext<'a> {
    source: &'static str,
    loc: UiLocale,
    user_inbound_tx: &'a UserInboundTx,
    system_inbound_tx: &'a SystemInboundTx,
    outbound_tx: &'a OutboundTx,
    config: &'a AgentLoopConfig,
    defer_tracker: &'a mut HashMap<u64, (u8, Instant)>,
    low_mem_defer_log: &'a mut Option<(Arc<str>, Instant)>,
}

/// run_worker_path 返回：当前轮 canonical final reply text。
pub enum WorkerOutcome {
    Content(String),
}

/// Agent 循环的存储与运行参数，由 main 构建并传入 run_agent_loop，减少参数数量。
pub struct AgentLoopConfig {
    pub runtime: crate::RuntimeServices,
    pub get_skill_descriptions: Arc<dyn Fn() -> String + Send + Sync>,
    pub tg_group_activation: Arc<str>,
    pub channel_capability_registry: Arc<crate::ChannelCapabilityRegistry>,
    pub strategy: AgentRunStrategy,
    /// 流式编辑器；仅当前通道支持 stream-edit 时由 main 传入。
    pub stream_editor: Option<Arc<dyn StreamEditor + Send + Sync>>,
    /// 流式编辑器对应的通道名；仅当前消息来自该通道时才允许流式编辑。
    pub stream_editor_channel: Option<Arc<str>>,
    /// Configure UI 本地 SSE broker；HTTP 负责写流，agent 只上报 progress/final。
    pub chat_streams: Arc<crate::chat_stream::ChatStreamBroker>,
    /// 当前 NVS 语言；工具与降级文案按此本地化。
    pub resolve_locale: std::sync::Arc<dyn Fn() -> UiLocale + Send + Sync>,
}

pub trait TypingNotifier: Send {
    fn notify(&mut self, channel: &str, chat_id: &str, http: &mut dyn PlatformHttpClient);
}

/// 单一 agent 执行面：同时消费 user/system 两条入站队列。
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run_agent_loop(
    http: &mut dyn PlatformHttpClient,
    worker_llm: &(dyn LlmClient + Send + Sync),
    registry: &crate::tools::ToolRegistry,
    config: &AgentLoopConfig,
    user_inbound_tx: UserInboundTx,
    user_inbound_rx: UserInboundRx,
    system_inbound_tx: SystemInboundTx,
    system_inbound_rx: InboundRx,
    outbound_tx: OutboundTx,
    typing_notifier: Option<Box<dyn TypingNotifier>>,
) -> Result<()> {
    run_agent_loop_main(
        http,
        worker_llm,
        registry,
        config,
        user_inbound_tx,
        user_inbound_rx,
        system_inbound_tx,
        system_inbound_rx,
        outbound_tx,
        typing_notifier,
    )
}
enum AgentRecvStatus {
    Message(Box<PcMsg>),
    Timeout,
    Disconnected,
}

const INBOUND_POLL_SLICE_MS: u64 = 200;
const MAX_CONSECUTIVE_USER_MSGS: u8 = 4;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn run_agent_loop_main(
    http: &mut dyn PlatformHttpClient,
    worker_llm: &(dyn LlmClient + Send + Sync),
    registry: &crate::tools::ToolRegistry,
    config: &AgentLoopConfig,
    user_inbound_tx: UserInboundTx,
    user_inbound_rx: UserInboundRx,
    system_inbound_tx: SystemInboundTx,
    system_inbound_rx: InboundRx,
    outbound_tx: OutboundTx,
    mut typing_notifier: Option<Box<dyn TypingNotifier>>,
) -> Result<()> {
    // Track repeated LLM failure for same request body, avoid infinite retry.
    // Key: u64 hash of (channel, chat_id, content) — avoids per-message format! String alloc.
    // Value: (failure count, last failure time) — entries expire after 5 minutes.
    let mut llm_failure_count: HashMap<u64, (u8, Instant)> = HashMap::new();
    // Reuse per-request tool repeat map to reduce heap churn.
    let mut tool_call_repeat_buf: HashMap<u64, u8> = HashMap::with_capacity(16);
    // Track consecutive defer count per message key to break infinite defer loops.
    let mut defer_tracker: HashMap<u64, (u8, Instant)> = HashMap::new();
    // Throttle "low memory, defer" log per chat_id to avoid log spam.
    let mut low_mem_defer_log: Option<(Arc<str>, Instant)> = None;
    // Periodic GC for llm_failure_count + defer_tracker: evict expired entries every N messages.
    let mut msg_since_gc: u16 = 0;
    const GC_INTERVAL_MSGS: u16 = 50;
    const FAILURE_EXPIRY: Duration = Duration::from_secs(300);
    const DEFER_EXPIRY: Duration = Duration::from_secs(300);
    const LATENCY_WARN_MS: u128 = 3000;
    let mut consecutive_user_msgs = 0u8;

    let recv_timeout = Duration::from_secs(INBOUND_RECV_TIMEOUT_SECS);
    loop {
        if !matches!(
            config.runtime.memory_system_kind.memory_profile(),
            crate::memory::MemoryProfile::Embedded
        ) {
            wake_due_detached_background_work(
                config.runtime.detached_work_store.as_ref(),
                &system_inbound_tx,
                2,
            );
        }
        let prefer_system_once = consecutive_user_msgs >= MAX_CONSECUTIVE_USER_MSGS;
        let mut before_poll = || {
            crate::runtime::service_write_back_tasks();
            #[cfg(not(any(target_arch = "xtensa", target_arch = "riscv32")))]
            {
                if let Err(error) = crate::runtime::drain_persisted_operator_maintenance_requests(
                    &system_inbound_tx,
                    4,
                ) {
                    log::warn!(
                        "[operator_maintenance] failed to drain persisted requests: {}",
                        error
                    );
                }
            }
        };
        let mut msg = match recv_next_agent_msg(
            &user_inbound_rx,
            &system_inbound_rx,
            recv_timeout,
            prefer_system_once,
            &mut before_poll,
        ) {
            AgentRecvStatus::Message(m) => *m,
            AgentRecvStatus::Timeout => {
                crate::platform::task_wdt::feed_current_task();
                continue;
            }
            AgentRecvStatus::Disconnected => break,
        };
        if msg.ingress == IngressKind::System
            && is_lane_background_job(&msg)
            && !is_detached_work_wake(&msg)
            && should_persist_background_job_as_detached(
                &msg,
                config.runtime.memory_system_kind.memory_profile(),
            )
        {
            match adopt_background_job_as_detached(
                config.runtime.detached_work_store.as_ref(),
                &msg,
                "background_job_adopted",
            ) {
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => {
                    log::warn!(
                        "[agent] failed to adopt background job channel={} chat_id={}: {}",
                        msg.channel,
                        msg.chat_id,
                        error
                    );
                    continue;
                }
            }
        }
        if msg.ingress == IngressKind::System {
            consecutive_user_msgs = 0;
        } else {
            consecutive_user_msgs = consecutive_user_msgs.saturating_add(1);
        }
        if msg.ingress == IngressKind::User {
            metrics::record_user_message_in();
            metrics::record_user_activity();
        } else {
            metrics::record_system_message_in();
        }
        crate::platform::task_wdt::feed_current_task();
        let loc = (config.resolve_locale)();
        let msg_start = Instant::now();
        msg.ensure_req_id();
        msg.settle_ingress_visibility_ack_claim(Duration::from_millis(
            INGRESS_VISIBILITY_ACK_SETTLE_MS,
        ));
        // Periodic GC: evict expired failure/defer entries to prevent unbounded growth.
        msg_since_gc += 1;
        if msg_since_gc >= GC_INTERVAL_MSGS
            || llm_failure_count.len() > 64
            || defer_tracker.len() > 64
        {
            msg_since_gc = 0;
            let now_gc = Instant::now();
            llm_failure_count.retain(|_, (_, ts)| now_gc.duration_since(*ts) < FAILURE_EXPIRY);
            defer_tracker.retain(|_, (_, ts)| now_gc.duration_since(*ts) < DEFER_EXPIRY);
        }

        let msg_key = {
            let mut hasher = DefaultHasher::new();
            msg.channel.hash(&mut hasher);
            msg.chat_id.hash(&mut hasher);
            msg.content.hash(&mut hasher);
            hasher.finish()
        };
        let now_for_key = Instant::now();
        if llm_failure_count
            .get(&msg_key)
            .map(|(count, ts)| *count >= 3 && now_for_key.duration_since(*ts) < FAILURE_EXPIRY)
            .unwrap_or(false)
        {
            match PcMsg::new_outbound_reply_to(&msg, tr(UiMessage::NodeMaintenance, loc)) {
                Ok(out) => {
                    let _ = try_send_outbound(&outbound_tx, out, "maintenance");
                }
                Err(error) => {
                    metrics::record_error_by_stage(error.metrics_stage());
                    log::error!(
                        "[agent] failed to build maintenance reply channel={} chat_id={}: {}",
                        msg.channel,
                        msg.chat_id,
                        error
                    );
                }
            }
            continue;
        }

        let work_class = classify_system_work(msg.channel.as_ref(), msg.ingress);

        if work_class.is_background_job() && is_lane_background_job(&msg) {
            run_background_job_with_accounting(
                http,
                worker_llm,
                config,
                &user_inbound_tx,
                &system_inbound_tx,
                &outbound_tx,
                loc,
                msg,
            );
            continue;
        }

        let admitted = match admit_turn(
            msg,
            msg_start,
            loc,
            &user_inbound_tx,
            &system_inbound_tx,
            &outbound_tx,
            config,
            &mut defer_tracker,
            &mut low_mem_defer_log,
        ) {
            Some(admitted) => admitted,
            None => continue,
        };
        let ingress_admission::AdmittedTurn {
            mut msg,
            msg_key,
            queue_wait_ms,
            admission_ms,
            _agent_task_guard: mut turn_guard,
        } = admitted;
        log_user_turn_memory_checkpoint("agent_turn_admitted", &msg);
        let turn_started_at_ms = now_unix_ms();
        let mut turn_ledger = build_turn_ledger_start(&msg, turn_started_at_ms);
        persist_turn_ledger(
            config.runtime.turn_ledger_store.as_ref(),
            &crate::memory::relationship_scope_id(&msg.channel, &msg.chat_id),
            &turn_ledger,
            "start",
        );
        if let Some(ref mut notifier) = typing_notifier {
            notifier.notify(&msg.channel, &msg.chat_id, http);
        }
        let worker_prepare_ms = msg_start.elapsed().as_millis().saturating_sub(admission_ms);
        if worker_prepare_ms >= 1000 {
            log::warn!(
                "[latency][agent:{}] req_id={} channel={} chat_id={} queue_wait_ms={} admission_ms={} worker_prepare_ms={} status=pre_worker_slow",
                AGENT_LOOP_TAG,
                msg.req_id.as_deref().unwrap_or_default(),
                msg.channel,
                msg.chat_id,
                queue_wait_ms,
                admission_ms,
                worker_prepare_ms
            );
        }
        let executed = execute_turn_boxed(
            http,
            worker_llm,
            &msg,
            &outbound_tx,
            msg.req_id.as_deref().unwrap_or_default(),
            registry,
            config,
            &mut tool_call_repeat_buf,
            loc,
        );
        log_user_turn_memory_checkpoint("agent_turn_after_execute", &msg);

        let executed = match executed {
            Ok(ok) => ok,
            Err(e) => {
                handle_worker_path_error(
                    e,
                    AGENT_LOOP_TAG,
                    &mut msg,
                    loc,
                    msg_start,
                    queue_wait_ms,
                    admission_ms,
                    worker_prepare_ms,
                    msg_key,
                    &mut llm_failure_count,
                    &user_inbound_tx,
                    &system_inbound_tx,
                    &outbound_tx,
                    config,
                    &mut turn_ledger,
                );
                continue;
            }
        };
        let finalized =
            match finalize_turn_boxed(http, worker_llm, config, &msg, loc, msg_start, executed) {
                Ok(finalized) => finalized,
                Err(e) => {
                    handle_worker_path_error(
                        e,
                        AGENT_LOOP_TAG,
                        &mut msg,
                        loc,
                        msg_start,
                        queue_wait_ms,
                        admission_ms,
                        worker_prepare_ms,
                        msg_key,
                        &mut llm_failure_count,
                        &user_inbound_tx,
                        &system_inbound_tx,
                        &outbound_tx,
                        config,
                        &mut turn_ledger,
                    );
                    continue;
                }
            };
        log_user_turn_memory_checkpoint("agent_turn_after_finalize", &msg);
        let handoff = deliver_turn(&outbound_tx, &msg, finalized.as_ref(), config);
        if handoff.delivered {
            turn_guard.finish_user_visible_delivery_window();
        }
        let checkpoint_ingress = msg.ingress;
        let checkpoint_channel = Arc::clone(&msg.channel);
        let checkpoint_chat_id = Arc::clone(&msg.chat_id);
        complete_turn_boxed(
            Box::new(LaneTurnFinalizeContext {
                worker_lane_tag: AGENT_LOOP_TAG,
                config,
                system_inbound_tx: &system_inbound_tx,
                msg: Box::new(msg),
                msg_start,
                queue_wait_ms,
                admission_ms,
                worker_prepare_ms,
                msg_key,
                turn_ledger: Box::new(turn_ledger),
                latency_warn_ms: LATENCY_WARN_MS,
            }),
            &mut llm_failure_count,
            &mut defer_tracker,
            finalized,
            handoff,
        );
        log_user_turn_memory_checkpoint_parts(
            "agent_turn_after_complete",
            checkpoint_ingress,
            checkpoint_channel.as_ref(),
            checkpoint_chat_id.as_ref(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
