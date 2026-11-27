use super::*;

pub(super) const AGENT_LOOP_TAG: &str = "main";

#[derive(Default)]
pub(super) struct WorkerLatency {
    pub(super) context_ms: u128,
    pub(super) request_semantics_ms: u128,
    pub(super) mental_privacy_review_ms: u128,
    pub(super) llm_round_total_ms: u128,
    pub(super) tool_exec_ms: u128,
    pub(super) session_write_ms: u128,
    pub(super) ttft_ms: Option<u128>,
    pub(super) react_rounds: u32,
    pub(super) tool_calls: u32,
}

pub(super) struct WorkerRunTelemetry {
    pub(super) streamed: bool,
    pub(super) latency: WorkerLatency,
    pub(super) delivery: DeliveryReport,
    pub(super) artifact_bundle: Option<crate::agent::final_reply::ReplyArtifactBundle>,
    pub(super) any_tool_round_executed: bool,
    pub(super) any_tool_used: bool,
    pub(super) tool_round_completion: ToolRoundCompletionTelemetry,
    pub(super) external_content_used: bool,
    pub(super) task_execution_used: bool,
    pub(super) foreground_work_context_present: bool,
    pub(super) pressure: crate::orchestrator::PressureLevel,
    pub(super) runtime_mode: crate::runtime::RuntimeModeSnapshot,
    pub(super) deliberation_class: crate::memory::TurnDeliberationClass,
    pub(super) reply_surface: ReplySurface,
    pub(super) prompt_recall_intent: crate::memory::PromptRecallIntent,
    pub(super) runtime_skill_selected_ids: Vec<String>,
    pub(super) task_learning_selected_ids: Vec<String>,
    pub(super) programmable_reasoning_intent: Option<ProgrammableReasoningIntent>,
    pub(super) counterfactual_analysis:
        Option<crate::agent::counterfactual::CounterfactualAnalysis>,
    pub(super) adversarial_arena_adjudication:
        Option<crate::reasoning::AdversarialArenaAdjudication>,
    pub(super) subject_state: Option<SubjectState>,
    pub(super) soul_feedback_projection: Option<SoulFeedbackProjection>,
    pub(super) mental_privacy_adjudication:
        Option<crate::memory::MentalPrivacyDisclosureAdjudication>,
    pub(super) persona_priority_adjudication: Option<PersonaPriorityAdjudication>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ToolRoundCompletionTelemetry {
    pub(super) had_mutating_effects: bool,
    pub(super) had_visible_outbound_side_effects: bool,
    pub(super) blocker: Option<crate::agent::WorkflowBlocker>,
}

pub(super) fn build_turn_observation_ledger(
    final_outcome: &str,
    is_interrupt: bool,
    telemetry: &WorkerRunTelemetry,
) -> Option<TurnObservationLedger> {
    let execution_class = if is_interrupt {
        TurnExecutionClass::Interrupted
    } else if telemetry.task_execution_used {
        TurnExecutionClass::TaskExecution
    } else if telemetry.any_tool_round_executed {
        TurnExecutionClass::ToolAssisted
    } else {
        TurnExecutionClass::DirectReply
    };
    let tool_path = if telemetry.task_execution_used {
        "task_execution"
    } else if telemetry.any_tool_round_executed {
        if telemetry.delivery.current_primary_delivered {
            "tool_primary_delivery"
        } else {
            "tool_reply"
        }
    } else if is_interrupt {
        "interrupt"
    } else {
        ""
    };
    let observation = TurnObservationLedger {
        execution_class,
        deliberation_class: telemetry.deliberation_class,
        final_outcome: normalize_turn_observation_text(final_outcome),
        pressure: telemetry.pressure.into(),
        mode: TurnModeSnapshotLedger {
            current_mode: telemetry.runtime_mode.current_mode.as_str().to_string(),
            allow_non_voice_outbound: telemetry
                .runtime_mode
                .action_budget
                .allow_non_voice_outbound,
            allow_idle_self_runtime: telemetry.runtime_mode.action_budget.allow_idle_self_runtime,
        },
        tool_path: TurnToolPathLedger {
            path: tool_path.to_string(),
            tool_calls: telemetry.latency.tool_calls,
            react_rounds: telemetry.latency.react_rounds,
            current_primary_delivered: telemetry.delivery.current_primary_delivered,
        },
        blocker: telemetry
            .tool_round_completion
            .blocker
            .as_ref()
            .map(|blocker| TurnBlockerLedger {
                kind: blocker.outcome_kind().as_str().to_string(),
                failed_calls: 1,
                total_calls: telemetry.latency.tool_calls.max(1),
            }),
    };
    observation.is_meaningful().then_some(observation)
}

pub(super) struct PreparedWorkerConversation {
    pub(super) runtime_carry: Box<PromptRuntimeCarry>,
    pub(super) subject_state: Option<Box<SubjectState>>,
    pub(super) soul_feedback_projection: Option<Box<SoulFeedbackProjection>>,
    pub(super) system: String,
    pub(super) messages: Vec<Message>,
    pub(super) system_scratch: String,
    pub(super) deliberation_gate: TurnDeliberationGate,
    pub(super) interactive_fast_path: bool,
    pub(super) allow_tool_round_recall_refill: bool,
    pub(super) prompt_memory_system_budget: usize,
    pub(super) pressure: crate::orchestrator::PressureLevel,
    pub(super) request_semantics: RequestSemantics,
    pub(super) active_task_context_present: bool,
    pub(super) governed_memory_evidence_present: bool,
    pub(super) mental_privacy_adjudication:
        Option<Box<crate::memory::MentalPrivacyDisclosureAdjudication>>,
    pub(super) persona_priority_adjudication: Option<Box<PersonaPriorityAdjudication>>,
}

pub(super) struct ToolCallExecutionResult {
    pub(super) result_owned: String,
    pub(super) failure_kind: Option<crate::agent::tool_outcome::ToolFailureKind>,
    pub(super) blocker: Option<crate::agent::WorkflowBlocker>,
    pub(super) call_succeeded: bool,
    pub(super) protocol_violation: bool,
    pub(super) had_mutating_effects: bool,
    pub(super) had_visible_outbound_side_effects: bool,
    pub(super) current_chat_primary_artifact:
        Option<crate::agent::final_reply::ReplyArtifactBundle>,
}

#[derive(Default)]
pub(super) struct RoundBatchState {
    pub(super) call_index: usize,
    pub(super) batch_total: usize,
    pub(super) completed_in_batch: usize,
    pub(super) halted_early: bool,
    pub(super) truncated: bool,
    pub(super) round_tool_success: bool,
    pub(super) used_external_content: bool,
    pub(super) had_mutating_effects: bool,
    pub(super) had_visible_outbound_side_effects: bool,
    pub(super) protocol_repair_exhausted: bool,
    pub(super) artifact_bundle: Option<crate::agent::final_reply::ReplyArtifactBundle>,
    pub(super) omitted_evidence_count: usize,
    pub(super) successful_tool_names: Vec<String>,
    pub(super) blocker: Option<crate::agent::WorkflowBlocker>,
}

pub(super) fn merge_reply_artifact_bundle(
    slot: &mut Option<crate::agent::final_reply::ReplyArtifactBundle>,
    next: crate::agent::final_reply::ReplyArtifactBundle,
) -> Result<()> {
    match slot {
        None => {
            *slot = Some(next);
            Ok(())
        }
        Some(existing) if *existing == next => Ok(()),
        Some(_) => Err(crate::error::Error::config(
            "reply_artifact_bundle_conflict",
            "multiple distinct current-chat primary artifacts were declared in one turn",
        )),
    }
}

pub(super) fn mark_ttft_if_visible(
    latency: &mut WorkerLatency,
    worker_start: Instant,
    content: &str,
) {
    if latency.ttft_ms.is_none() && !content.trim().is_empty() {
        latency.ttft_ms = Some(worker_start.elapsed().as_millis());
    }
}

pub(super) fn build_json_error_object(message: &str) -> String {
    let mut out = String::with_capacity(message.len().saturating_add(16));
    out.push_str("{\"error\":");
    push_json_string_escaped(&mut out, message);
    out.push('}');
    out
}

pub(super) fn generate_task_run_id(msg: &PcMsg) -> String {
    let ts = now_unix_ms() & 0x00ff_ffff_ffff;
    let mut hasher = DefaultHasher::new();
    msg.channel.hash(&mut hasher);
    msg.chat_id.hash(&mut hasher);
    msg.content.hash(&mut hasher);
    let short = hasher.finish() & 0xffff;
    format!("tr{ts:010x}{short:04x}")
}

pub(super) fn build_task_step_request(
    record: &TaskRunRecord,
    step: &TaskStep,
    artifacts: &[TaskArtifactRecord],
) -> String {
    let mut out = String::new();
    out.push_str("Internal task execution step.\n");
    out.push_str("Do not answer the user directly. Complete only the current step.\n");
    out.push_str(&format!("Run id: {}\n", record.run.run_id));
    out.push_str(&format!("Task title: {}\n", record.run.title));
    out.push_str(&format!("Goal: {}\n", record.plan.goal));
    out.push_str(&format!(
        "Completion definition: {}\n",
        record.plan.completion_definition
    ));
    out.push_str(&format!(
        "Current step: {} [{}]\nInstruction: {}\n",
        step.title, step.step_id, step.instruction
    ));
    out.push_str(&format!(
        "Tool budget: {} | Retry budget: {} | Attempt: {}\n",
        step.tool_budget, step.retry_budget, step.attempt_count
    ));
    if !step.expected_artifacts.is_empty() {
        out.push_str("Expected artifacts:\n");
        for item in &step.expected_artifacts {
            out.push_str("- ");
            out.push_str(item);
            out.push('\n');
        }
    }
    if !step.review_criteria.is_empty() {
        out.push_str("Review criteria:\n");
        for item in &step.review_criteria {
            out.push_str("- ");
            out.push_str(item);
            out.push('\n');
        }
    }
    if !artifacts.is_empty() {
        out.push_str("Recent task artifacts:\n");
        for artifact in artifacts.iter().take(TASK_EXECUTION_ARTIFACT_PREVIEW_LIMIT) {
            out.push_str(&format!(
                "- {:?} {}: {}\n",
                artifact.artifact.kind, artifact.artifact.artifact_id, artifact.artifact.summary
            ));
        }
    }
    out.push_str(
        "Return only the step result, blocker, or concrete evidence gathered in this step.",
    );
    out
}

pub(super) fn build_task_review_request(
    record: &TaskRunRecord,
    step: &TaskStep,
    step_result_artifact: &TaskArtifactRecord,
    existing_artifacts: &[TaskArtifactRecord],
) -> String {
    let mut out = String::new();
    out.push_str("Review the latest task step.\n");
    out.push_str(&format!("Run id: {}\n", record.run.run_id));
    out.push_str(&format!("Task title: {}\n", record.run.title));
    out.push_str(&format!("Goal: {}\n", record.plan.goal));
    out.push_str(&format!(
        "Completion definition: {}\n",
        record.plan.completion_definition
    ));
    out.push_str(&format!(
        "Current step: {} [{}]\nInstruction: {}\n",
        step.title, step.step_id, step.instruction
    ));
    if !step.review_criteria.is_empty() {
        out.push_str("Review criteria:\n");
        for criterion in &step.review_criteria {
            out.push_str("- ");
            out.push_str(criterion);
            out.push('\n');
        }
    }
    out.push_str("Current step result artifact:\n");
    out.push_str(&format!(
        "- {} | {}\n",
        step_result_artifact.artifact.artifact_id, step_result_artifact.artifact.summary
    ));
    out.push_str(step_result_artifact.content.trim());
    out.push('\n');
    if !existing_artifacts.is_empty() {
        out.push_str("Existing task workspace artifacts you may reference by artifact id:\n");
        for artifact in existing_artifacts
            .iter()
            .take(TASK_EXECUTION_ARTIFACT_PREVIEW_LIMIT)
        {
            out.push_str(&format!(
                "- {} | {:?} | {}\n",
                artifact.artifact.artifact_id, artifact.artifact.kind, artifact.artifact.summary
            ));
        }
    }
    out.push_str(
        "Decide whether the step passed, needs retry, requires plan revision, should abort, or should finish partially. Also classify durable facts, reusable procedures, evidence-only material, and transient artifact ids for routing.",
    );
    out
}

pub(super) fn build_task_finisher_request(
    record: &TaskRunRecord,
    artifacts: &[TaskArtifactRecord],
) -> String {
    let mut out = String::new();
    out.push_str("Finalize the task run for the user.\n");
    out.push_str(&format!("Run id: {}\n", record.run.run_id));
    out.push_str(&format!("Status: {:?}\n", record.run.status));
    out.push_str(&format!("Task title: {}\n", record.run.title));
    out.push_str(&format!("Goal: {}\n", record.plan.goal));
    out.push_str(&format!(
        "Completion definition: {}\n",
        record.plan.completion_definition
    ));
    if !record.run.final_summary.is_empty() {
        out.push_str(&format!(
            "Execution summary: {}\n",
            record.run.final_summary
        ));
    }
    if !record.run.failure_reason.is_empty() {
        out.push_str(&format!(
            "Failure or blocker: {}\n",
            record.run.failure_reason
        ));
    }
    out.push_str("Step status:\n");
    for step in &record.plan.ordered_steps {
        out.push_str(&format!(
            "- [{}] {:?}: {}",
            step.step_id, step.status, step.title
        ));
        if !step.last_review_summary.is_empty() {
            out.push_str(" | ");
            out.push_str(step.last_review_summary.trim());
        }
        out.push('\n');
    }
    if !artifacts.is_empty() {
        out.push_str("Task artifacts:\n");
        for artifact in artifacts.iter().take(TASK_EXECUTION_ARTIFACT_PREVIEW_LIMIT) {
            out.push_str(&format!(
                "- {:?}: {}\n",
                artifact.artifact.kind, artifact.content
            ));
        }
    }
    out.push_str("Write the final user-facing reply now.");
    out
}

pub(super) fn build_task_artifact_record(
    run_id: &str,
    step_id: &str,
    kind: TaskArtifactKind,
    content: &str,
    provenance: &str,
    sequence: usize,
    now_secs: u64,
) -> TaskArtifactRecord {
    let artifact_id = format!("a{sequence:02}");
    let content_ref = if cfg!(any(target_arch = "xtensa", target_arch = "riscv32")) {
        format!("x/a/{}_{}.j", run_id, artifact_id)
    } else {
        format!("memory/task_artifacts/{run_id}/{artifact_id}.json")
    };
    TaskArtifactRecord {
        artifact: TaskArtifact {
            artifact_id,
            run_id: run_id.to_string(),
            step_id: step_id.to_string(),
            kind,
            summary: summarize_task_artifact_content(content),
            content_ref,
            provenance: truncate_content_to_max(provenance, 240).into_owned(),
            created_at: now_secs,
        },
        content: truncate_content_to_max(content.trim(), 4 * 1024).into_owned(),
    }
}

pub(super) fn build_task_ledger_entry(
    run_id: &str,
    step_id: &str,
    kind: TaskLedgerKind,
    run_status: TaskRunStatus,
    message: &str,
    sequence: u32,
    now_secs: u64,
) -> TaskExecutionLedgerEntry {
    TaskExecutionLedgerEntry {
        sequence,
        run_id: run_id.to_string(),
        step_id: step_id.to_string(),
        kind,
        run_status,
        message: truncate_content_to_max(message.trim(), 320).into_owned(),
        recorded_at: now_secs,
    }
}
