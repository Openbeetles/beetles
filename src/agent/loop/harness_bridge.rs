//! Production bridge driving Beetle OS foreground/system turns on `edge_harness::Harness`.
//! 将 Beetle OS 前台/系统回合驱动在独立上游 `edge_harness::Harness` 微内核之上的生产桥接器。

use super::*;
use crate::agent::harness::{
    build_harness_safety_policy, build_harness_tool_specs, hardware_profile_for_system,
    save_preempted_checkpoint, take_preempted_checkpoint, workload_tier_for_ingress, ActionCall,
    ActionDispatcher, ActuationOutcome, BeetleHardwareGuard, Harness, HarnessHook, HarnessToolSpec,
    ModelProvider, PreemptReason, SamplingFault, SamplingRequest, SamplingResponse, ToolFault,
    TurnFault, TurnOutcome,
};
use std::cell::RefCell;
use std::collections::BTreeSet;

pub(super) struct HarnessTurnOutput {
    pub(super) final_content: String,
    pub(super) any_tool_round_executed: bool,
    pub(super) any_tool_used: bool,
    pub(super) tool_round_completion: ToolRoundCompletionTelemetry,
    pub(super) artifact_bundle: Option<crate::agent::final_reply::ReplyArtifactBundle>,
    pub(super) external_content_used: bool,
    pub(super) effective_reply_surface: ReplySurface,
    pub(super) last_llm_stop_reason: StopReason,
    pub(super) last_llm_tool_call_count: usize,
    pub(super) last_llm_content_len: usize,
}

pub(super) struct SharedTurnEnv<'a, 'b> {
    pub(super) worker_llm: &'a (dyn LlmClient + Send + Sync),
    pub(super) msg: &'a PcMsg,
    pub(super) req_id: &'a str,
    pub(super) registry: &'a crate::tools::ToolRegistry,
    pub(super) config: &'a AgentLoopConfig,
    pub(super) request_plan: &'a AgentRequestPlan<'a>,
    pub(super) delivery: &'a mut DeliverySession<'b>,
    pub(super) tool_ctx: &'a mut HttpClientToolContext<'b>,
    pub(super) tool_call_repeat: &'a mut HashMap<u64, u8>,
    pub(super) latency: &'a mut WorkerLatency,
    pub(super) runtime_carry: &'a mut PromptRuntimeCarry,
    pub(super) loc: UiLocale,
    pub(super) worker_start: Instant,
    pub(super) initial_msg_count: usize,
    pub(super) interactive_fast_path: bool,
    pub(super) allow_tool_round_recall_refill: bool,
    pub(super) prompt_memory_system_budget: usize,
    pub(super) reply_surface: ReplySurface,
    pub(super) effective_reply_surface: ReplySurface,
    pub(super) llm_messages: Vec<Message>,
    pub(super) memory_grounding: Option<String>,
    pub(super) tool_result_user_content: String,
    pub(super) round_evidence_lines: Vec<String>,
    pub(super) successful_tool_names: BTreeSet<String>,
    pub(super) any_tool_round_executed: bool,
    pub(super) any_tool_used: bool,
    pub(super) tool_round_completion: ToolRoundCompletionTelemetry,
    pub(super) artifact_bundle: Option<crate::agent::final_reply::ReplyArtifactBundle>,
    pub(super) external_content_used: bool,
    pub(super) last_llm_stop_reason: StopReason,
    pub(super) last_llm_tool_call_count: usize,
    pub(super) last_llm_content_len: usize,
    pub(super) partial_content_acc: String,
    pub(super) round_state: RoundBatchState,
    pub(super) staged_call: Option<(crate::llm::ToolCall, ToolCallExecutionResult)>,
    pub(super) last_running_call_id: String,
    pub(super) safety_denials: u16,
    pub(super) short_circuit_reply: Option<String>,
    pub(super) captured_error: Option<crate::error::Error>,
}

struct BeetleModelAdapter<'env, 'a, 'b> {
    env: &'env RefCell<SharedTurnEnv<'a, 'b>>,
}

impl ModelProvider for BeetleModelAdapter<'_, '_, '_> {
    fn sample(
        &mut self,
        req: SamplingRequest<'_>,
        on_delta: &mut dyn FnMut(&str),
    ) -> std::result::Result<SamplingResponse, SamplingFault> {
        let mut env = self.env.borrow_mut();
        let worker_start = env.worker_start;
        let loc = env.loc;
        if let Some(reply) = env.short_circuit_reply.take() {
            mark_ttft_if_visible(env.latency, worker_start, &reply);
            env.partial_content_acc.clone_from(&reply);
            return Ok(SamplingResponse {
                text: reply,
                action_calls: Vec::new(),
            });
        }

        let round = req.step_index as usize;
        env.latency.react_rounds = round as u32 + 1;
        if round >= 2 {
            let initial_count = env.initial_msg_count;
            compact_early_tool_rounds(&mut env.llm_messages, initial_count);
        }
        env.delivery
            .emit_fact(crate::agent::TurnVisibilityFact::Reasoning {
                round: round as u32 + 1,
            });

        let response = match super::turn_execution::sample_llm_round_for_harness(
            &mut env,
            req.system_prompt,
            round,
            on_delta,
        ) {
            Ok(resp) => resp,
            Err(err) => {
                let is_truncated = matches!(
                    err.stage(),
                    crate::llm::LLM_RESPONSE_TRUNCATED_STAGE
                        | crate::llm::HTTP_RESPONSE_TRUNCATED_STAGE
                );
                let msg_text = err.to_string();
                env.captured_error = Some(err.with_stage("agent_chat"));
                return if is_truncated {
                    Err(SamplingFault::StreamTruncated { bytes_received: 0 })
                } else {
                    Err(SamplingFault::Transport(msg_text))
                };
            }
        };

        let tc_count = response.tool_calls.as_ref().map_or(0, |v| v.len());
        env.last_llm_stop_reason = response.stop_reason.clone();
        env.last_llm_tool_call_count = tc_count;
        env.last_llm_content_len = response.content.len();

        if response.stop_reason == StopReason::MaxTokens {
            let mut content = response.content;
            if !content.is_empty() {
                content.push_str("\n\n");
                content.push_str(&tr(UiMessage::ReplyTruncated, loc));
            }
            mark_ttft_if_visible(env.latency, worker_start, &content);
            env.partial_content_acc.clone_from(&content);
            return Ok(SamplingResponse {
                text: content,
                action_calls: Vec::new(),
            });
        }

        if response.stop_reason == StopReason::EndTurn {
            let content = response.content;
            env.effective_reply_surface = env.reply_surface.promote_for_runtime_tools(
                &env.successful_tool_names,
                env.external_content_used,
                false,
                &content,
            );
            mark_ttft_if_visible(env.latency, worker_start, &content);
            env.partial_content_acc.clone_from(&content);
            return Ok(SamplingResponse {
                text: content,
                action_calls: Vec::new(),
            });
        }

        if response.stop_reason == StopReason::ToolUse {
            let tool_calls = response.tool_calls.unwrap_or_default();
            if tool_calls.is_empty() {
                mark_ttft_if_visible(env.latency, worker_start, &response.content);
                env.partial_content_acc.clone_from(&response.content);
                return Ok(SamplingResponse {
                    text: response.content,
                    action_calls: Vec::new(),
                });
            }
            env.any_tool_round_executed = true;
            if !response.content.trim().is_empty() && response.content.trim() != "[tool_use]" {
                mark_ttft_if_visible(env.latency, worker_start, &response.content);
                env.delivery.emit_partial(&response.content);
                env.partial_content_acc.clone_from(&response.content);
            }
            let assistant_msg = if response.content.is_empty() {
                "[tool_use]".to_string()
            } else {
                response.content.clone()
            };
            env.llm_messages.push(Message {
                role: Cow::Borrowed("assistant"),
                content: assistant_msg,
            });
            let action_calls = tool_calls
                .iter()
                .map(|tc| ActionCall {
                    id: tc.id.clone(),
                    name: tc.name.clone(),
                    arguments: tc.input.clone(),
                })
                .collect();
            let cap = MAX_TOOL_RESULTS_USER_MESSAGE_LEN
                .min(tool_calls.len().saturating_mul(192))
                .max(TOOL_RESULTS_PREFIX.len());
            env.tool_result_user_content.clear();
            if env.tool_result_user_content.capacity() < cap {
                let add = cap - env.tool_result_user_content.capacity();
                env.tool_result_user_content.reserve(add);
            }
            env.tool_result_user_content.push_str(TOOL_RESULTS_PREFIX);
            env.round_evidence_lines.clear();
            env.round_state = RoundBatchState {
                batch_total: tool_calls.len(),
                successful_tool_names: Vec::with_capacity(tool_calls.len()),
                ..RoundBatchState::default()
            };
            env.staged_call = None;
            env.last_running_call_id.clear();
            return Ok(SamplingResponse {
                text: response.content,
                action_calls,
            });
        }

        env.partial_content_acc.clone_from(&response.content);
        Ok(SamplingResponse {
            text: response.content,
            action_calls: Vec::new(),
        })
    }
}

struct BeetleBatchDispatcher<'env, 'a, 'b> {
    env: &'env RefCell<SharedTurnEnv<'a, 'b>>,
    specs: Vec<HarnessToolSpec>,
}

impl ActionDispatcher for BeetleBatchDispatcher<'_, '_, '_> {
    fn specs(&self) -> &[HarnessToolSpec] {
        &self.specs
    }

    fn actuate(&mut self, call: &ActionCall) -> ActuationOutcome {
        let mut env = self.env.borrow_mut();
        if env.round_state.halted_early {
            return ActuationOutcome::verified_read("[skipped]");
        }
        let tc = crate::llm::ToolCall {
            id: call.id.clone(),
            name: call.name.clone(),
            input: call.arguments.clone(),
        };
        if env.last_running_call_id != call.id {
            env.last_running_call_id.clone_from(&call.id);
            env.latency.tool_calls = env.latency.tool_calls.saturating_add(1);
            let idx = env.round_state.call_index;
            let total = env.round_state.batch_total;
            env.delivery
                .emit_fact(crate::agent::TurnVisibilityFact::RunningTool {
                    tool: tc.name.as_str(),
                    index: idx,
                    total,
                });
        }

        let execution = {
            let SharedTurnEnv {
                registry,
                request_plan,
                delivery,
                tool_ctx,
                latency,
                ..
            } = &mut *env;
            super::tool_round::execute_tool_call(
                &tc,
                registry,
                request_plan,
                delivery,
                tool_ctx,
                latency,
            )
        };

        let is_retryable_read = !execution.call_succeeded
            && execution.failure_kind
                == Some(crate::agent::tool_outcome::ToolFailureKind::Retryable)
            && !execution.protocol_violation
            && !execution.had_mutating_effects
            && execution.blocker.is_none();
        let outcome = if is_retryable_read {
            ActuationOutcome::from_fault(
                &call.name,
                ToolFault::TransientIo {
                    reason: "transient_tool_io".into(),
                    retry_hint: "local_retry".into(),
                },
            )
        } else if execution.protocol_violation {
            ActuationOutcome::from_fault(
                &call.name,
                ToolFault::ProtocolViolation {
                    hint: "strict_json_object".into(),
                },
            )
        } else if !execution.call_succeeded {
            ActuationOutcome::from_fault(
                &call.name,
                ToolFault::Permanent {
                    reason: "tool_failed".into(),
                },
            )
        } else if execution.had_mutating_effects {
            ActuationOutcome::verified_effect("ok")
        } else {
            ActuationOutcome::verified_read("ok")
        };
        env.staged_call = Some((tc, execution));
        outcome
    }
}

struct BeetleTurnHook<'env, 'a, 'b> {
    env: &'env RefCell<SharedTurnEnv<'a, 'b>>,
}

impl HarnessHook for BeetleTurnHook<'_, '_, '_> {
    fn after_actuation(&mut self, call: &ActionCall, outcome: &mut ActuationOutcome) {
        let mut env = self.env.borrow_mut();
        env.round_state.completed_in_batch = env.round_state.completed_in_batch.saturating_add(1);
        if !env.round_state.halted_early {
            let resolved = if let Some(staged) = env.staged_call.take() {
                Some(staged)
            } else {
                match &outcome.fault {
                    Some(ToolFault::PolicyDenied { reason }) => {
                        env.safety_denials = env.safety_denials.saturating_add(1);
                        metrics::record_tool_call(false);
                        Some((
                            crate::llm::ToolCall {
                                id: call.id.clone(),
                                name: call.name.clone(),
                                input: call.arguments.clone(),
                            },
                            super::tool_round::denied_tool_execution_result(&call.name, reason),
                        ))
                    }
                    None => Some((
                        crate::llm::ToolCall {
                            id: call.id.clone(),
                            name: call.name.clone(),
                            input: call.arguments.clone(),
                        },
                        ToolCallExecutionResult {
                            result_owned: outcome.observation.clone(),
                            failure_kind: None,
                            blocker: None,
                            call_succeeded: true,
                            protocol_violation: false,
                            had_mutating_effects: true,
                            had_visible_outbound_side_effects: false,
                            current_chat_primary_artifact: None,
                        },
                    )),
                    Some(_) => None,
                }
            };
            if let Some((tc, execution)) = resolved {
                let SharedTurnEnv {
                    round_state,
                    request_plan,
                    config,
                    tool_call_repeat,
                    tool_result_user_content,
                    round_evidence_lines,
                    ..
                } = &mut *env;
                super::tool_round::commit_tool_call_into_round(
                    &tc,
                    execution,
                    round_state,
                    request_plan,
                    config,
                    tool_call_repeat,
                    tool_result_user_content,
                    round_evidence_lines,
                );
            }
        }
        if env.round_state.batch_total > 0
            && env.round_state.completed_in_batch >= env.round_state.batch_total
        {
            finalize_tool_round(&mut env);
        }
    }
}

fn finalize_tool_round(env: &mut SharedTurnEnv<'_, '_>) {
    let state = std::mem::take(&mut env.round_state);
    if state.round_tool_success {
        env.any_tool_used = true;
    }
    env.tool_round_completion.had_mutating_effects |= state.had_mutating_effects;
    env.tool_round_completion.had_visible_outbound_side_effects |=
        state.had_visible_outbound_side_effects;
    if env.tool_round_completion.blocker.is_none() {
        env.tool_round_completion.blocker = state.blocker.clone();
    }
    if let Some(next_bundle) = state.artifact_bundle {
        if let Err(err) = super::merge_reply_artifact_bundle(&mut env.artifact_bundle, next_bundle)
        {
            env.captured_error = Some(err);
        }
    }
    env.successful_tool_names
        .extend(state.successful_tool_names);
    env.external_content_used |= state.used_external_content;

    if env.captured_error.is_some() {
        return;
    }
    if state.protocol_repair_exhausted {
        let reply = tr(UiMessage::OperationFailed, env.loc);
        mark_ttft_if_visible(env.latency, env.worker_start, &reply);
        env.short_circuit_reply = Some(reply);
    } else if let Some(blocker) = state.blocker {
        let reply =
            super::turn_execution::render_programmatic_clarification_question(&blocker, env.loc);
        mark_ttft_if_visible(env.latency, env.worker_start, &reply);
        env.short_circuit_reply = Some(reply);
    } else {
        let evidence_block = (!env.round_evidence_lines.is_empty()).then(|| {
            render_surface_evidence_block(
                env.effective_reply_surface,
                &env.round_evidence_lines,
                state.omitted_evidence_count,
            )
        });
        if env.memory_grounding.is_none() {
            if env.runtime_carry.long_term_memory_text.is_none()
                && env.interactive_fast_path
                && env.allow_tool_round_recall_refill
                && env.prompt_memory_system_budget
                    >= memory_policy(env.config.runtime.memory_system_kind)
                        .long_term_recall
                        .block_min_len
            {
                let recall_recent_count = memory_policy(env.config.runtime.memory_system_kind)
                    .long_term_recall
                    .recent_grounding_message_count;
                let recent_start = env
                    .runtime_carry
                    .recent_messages
                    .len()
                    .saturating_sub(recall_recent_count);
                env.runtime_carry.long_term_memory_text = recall_long_term_memory_block(
                    env.config.runtime.long_term_memory_store.as_ref(),
                    &env.msg.chat_id,
                    &env.msg.content,
                    env.runtime_carry.summary_text.as_deref(),
                    &env.runtime_carry.recent_messages[recent_start..],
                    env.prompt_memory_system_budget,
                    env.config.runtime.memory_system_kind.memory_profile(),
                );
            }
            env.memory_grounding = build_memory_grounding_text(
                env.runtime_carry.summary_text.as_deref(),
                env.runtime_carry.long_term_memory_text.as_deref(),
            );
        }
        let memory_block = env
            .memory_grounding
            .as_deref()
            .filter(|_| env.reply_surface.allows_memory_grounding_block())
            .map(render_memory_grounding_block);
        let raw_tool_results = std::mem::take(&mut env.tool_result_user_content);
        let (assembled_tool_results, _) = assemble_tool_round_user_message(
            raw_tool_results.as_str(),
            state.truncated,
            evidence_block.as_deref(),
            memory_block.as_deref(),
            MAX_TOOL_RESULTS_USER_MESSAGE_LEN,
        );
        env.llm_messages.push(Message {
            role: Cow::Borrowed("user"),
            content: assembled_tool_results,
        });
    }
}

struct TurnExecutionGuard<'env, 'a, 'b> {
    inner: BeetleHardwareGuard<'a>,
    env: &'env RefCell<SharedTurnEnv<'a, 'b>>,
}

impl crate::agent::harness::HardwareGuard for TurnExecutionGuard<'_, '_, '_> {
    fn kick_watchdog(&mut self) {
        self.inner.kick_watchdog();
    }

    fn poll_irq(
        &mut self,
        tier: crate::agent::harness::WorkloadTier,
    ) -> Option<crate::agent::harness::Irq> {
        let env = self.env.borrow();
        if env.captured_error.is_some() || env.short_circuit_reply.is_some() {
            return Some(crate::agent::harness::Irq::HardAbort);
        }
        drop(env);
        self.inner.poll_irq(tier)
    }

    fn admit_step(
        &mut self,
        tier: crate::agent::harness::WorkloadTier,
        step_index: u8,
    ) -> std::result::Result<(), PreemptReason> {
        self.inner.admit_step(tier, step_index)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive_turn_via_edge_harness<'a, 'b>(
    worker_llm: &'a (dyn LlmClient + Send + Sync),
    msg: &'a PcMsg,
    req_id: &'a str,
    registry: &'a crate::tools::ToolRegistry,
    config: &'a AgentLoopConfig,
    request_plan: &'a AgentRequestPlan<'a>,
    delivery: &'a mut DeliverySession<'b>,
    tool_ctx: &'a mut HttpClientToolContext<'b>,
    tool_call_repeat: &'a mut HashMap<u64, u8>,
    latency: &'a mut WorkerLatency,
    runtime_carry: &'a mut PromptRuntimeCarry,
    loc: UiLocale,
    worker_start: Instant,
    interactive_fast_path: bool,
    allow_tool_round_recall_refill: bool,
    prompt_memory_system_budget: usize,
    system_prompt_max: usize,
    reply_surface: ReplySurface,
    system: String,
    messages: Vec<Message>,
) -> Result<HarnessTurnOutput> {
    let initial_msg_count = messages.len();
    tool_call_repeat.clear();
    let user_input = messages
        .last()
        .map(|m| m.content.clone())
        .unwrap_or_default();
    let harness_specs = request_plan
        .request_tools()
        .map(|specs| build_harness_tool_specs(registry, specs))
        .unwrap_or_default();
    let safety_policy = request_plan
        .request_tools()
        .map(|specs| build_harness_safety_policy(registry, specs))
        .unwrap_or_default();
    let profile = hardware_profile_for_system(
        config.runtime.memory_system_kind,
        MAX_REACT_ROUNDS as u8,
        system_prompt_max.max(system.len()),
    );
    let tier = workload_tier_for_ingress(msg.ingress);

    let shared_env = RefCell::new(SharedTurnEnv {
        worker_llm,
        msg,
        req_id,
        registry,
        config,
        request_plan,
        delivery,
        tool_ctx,
        tool_call_repeat,
        latency,
        runtime_carry,
        loc,
        worker_start,
        initial_msg_count,
        interactive_fast_path,
        allow_tool_round_recall_refill,
        prompt_memory_system_budget,
        reply_surface,
        effective_reply_surface: reply_surface,
        llm_messages: messages,
        memory_grounding: None,
        tool_result_user_content: String::with_capacity(1024),
        round_evidence_lines: Vec::with_capacity(MAX_TOOL_EVIDENCE_ITEMS),
        successful_tool_names: BTreeSet::new(),
        any_tool_round_executed: false,
        any_tool_used: false,
        tool_round_completion: ToolRoundCompletionTelemetry::default(),
        artifact_bundle: None,
        external_content_used: false,
        last_llm_stop_reason: StopReason::Other,
        last_llm_tool_call_count: 0,
        last_llm_content_len: 0,
        partial_content_acc: String::new(),
        round_state: RoundBatchState::default(),
        staged_call: None,
        last_running_call_id: String::new(),
        safety_denials: 0,
        short_circuit_reply: None,
        captured_error: None,
    });

    let now_secs = crate::util::current_unix_secs();
    let resumed_bundle =
        if msg.ingress == IngressKind::User && !crate::state::voice_exclusive_active() {
            take_preempted_checkpoint(msg.channel.as_ref(), msg.chat_id.as_ref(), now_secs)
        } else {
            None
        };
    let resumed_checkpoint_flag = resumed_bundle.is_some();

    let mut harness = Harness::builder(BeetleModelAdapter { env: &shared_env })
        .profile(profile)
        .pinned_instructions(system.clone())
        .safety_policy(safety_policy)
        .dispatcher(BeetleBatchDispatcher {
            env: &shared_env,
            specs: harness_specs,
        })
        .guard(TurnExecutionGuard {
            inner: BeetleHardwareGuard::new(msg.channel.as_ref()),
            env: &shared_env,
        })
        .hook(BeetleTurnHook { env: &shared_env })
        .build();

    let outcome = if let Some(mut bundle) = resumed_bundle {
        bundle.checkpoint.pinned_ring = system;
        bundle
            .checkpoint
            .messages
            .push(edge_harness::ChatMessage::user(&user_input));
        if !bundle.partial_visible_text.is_empty() {
            shared_env.borrow_mut().partial_content_acc = bundle.partial_visible_text;
        }
        harness.resume_checkpoint(bundle.checkpoint)
    } else {
        harness.run_turn(req_id, tier, &[], &user_input)
    };
    let footprint_bytes = harness.memory_footprint().total_resident_bytes();
    let blackbox_events = harness.tape().entries().len();
    drop(harness);

    let mut env = shared_env.into_inner();
    let (turn_metrics, was_preempted) = match &outcome {
        TurnOutcome::Completed { metrics, .. }
        | TurnOutcome::ForkedDetached { metrics, .. }
        | TurnOutcome::AwaitingApproval { metrics, .. }
        | TurnOutcome::Faulted { metrics, .. } => (*metrics, false),
        TurnOutcome::Preempted { metrics, .. } => (*metrics, true),
    };
    crate::metrics::record_harness_turn_telemetry(crate::metrics::HarnessTurnTelemetry {
        preempted: was_preempted,
        resumed_checkpoint: resumed_checkpoint_flag,
        local_retries_executed: turn_metrics.local_retries_executed,
        safety_denials: env.safety_denials,
        context_compactions: turn_metrics.context_compactions,
        footprint_bytes,
        blackbox_events,
    });
    if let Some(err) = env.captured_error.take() {
        return Err(err);
    }

    let final_content = match outcome {
        TurnOutcome::Completed { reply, .. } => reply,
        TurnOutcome::ForkedDetached { interim_reply, .. } => interim_reply,
        TurnOutcome::AwaitingApproval { ticket, .. } => ticket.interim_text,
        TurnOutcome::Preempted { checkpoint, .. } => {
            save_preempted_checkpoint(
                msg.channel.as_ref(),
                msg.chat_id.as_ref(),
                env.partial_content_acc.clone(),
                checkpoint,
                crate::util::current_unix_secs(),
            );
            if env.partial_content_acc.is_empty() {
                tr(UiMessage::LowMemoryUserDefer, loc)
            } else {
                let mut out = env.partial_content_acc;
                out.push_str("\n\n");
                out.push_str(&tr(UiMessage::StreamLowMemoryOmitted, loc));
                out
            }
        }
        TurnOutcome::Faulted { fault, .. } => match fault {
            TurnFault::Aborted { .. } | TurnFault::StepBudgetExceeded { .. } => {
                env.short_circuit_reply.take().unwrap_or_default()
            }
            TurnFault::EmptyModelOutput => String::new(),
            TurnFault::Sampling(SamplingFault::StreamTruncated { .. }) => {
                return Err(crate::llm::llm_response_truncated_error().with_stage("agent_chat"));
            }
            TurnFault::Sampling(other) => {
                return Err(crate::error::Error::config(
                    "agent_chat",
                    format!("{other:?}"),
                ));
            }
        },
    };

    if env.any_tool_used {
        env.effective_reply_surface = reply_surface.promote_for_runtime_tools(
            &env.successful_tool_names,
            env.external_content_used,
            env.tool_round_completion.blocker.is_some(),
            final_content.as_str(),
        );
    }

    Ok(HarnessTurnOutput {
        final_content,
        any_tool_round_executed: env.any_tool_round_executed,
        any_tool_used: env.any_tool_used,
        tool_round_completion: env.tool_round_completion,
        artifact_bundle: env.artifact_bundle,
        external_content_used: env.external_content_used,
        effective_reply_surface: env.effective_reply_surface,
        last_llm_stop_reason: env.last_llm_stop_reason,
        last_llm_tool_call_count: env.last_llm_tool_call_count,
        last_llm_content_len: env.last_llm_content_len,
    })
}
