//! Canonical domain mappings between Beetle OS truth sources and `edge_harness` primitives.
//! Beetle OS 领域真源与 `edge_harness` 微内核原语的唯一收口映射层。

use crate::bus::IngressKind;
use crate::llm::ToolSpec as LlmToolSpec;
use crate::memory::MemorySystemKind;
use crate::tools::{ToolEffectClass, ToolRegistry};
use edge_harness::{
    ActionTarget, EffectClass, HardwareProfile, SafetyPolicy, SafetyRule,
    ToolSpec as HarnessToolSpec, WorkloadTier,
};

/// Resolve the `edge_harness::HardwareProfile` matching Beetle's active memory/hardware tier.
pub fn hardware_profile_for_system(
    memory_system_kind: MemorySystemKind,
    max_react_rounds: u8,
    system_prompt_max: usize,
) -> HardwareProfile {
    let mut profile = match memory_system_kind {
        MemorySystemKind::EspCompact => HardwareProfile::mcu_compact(),
        MemorySystemKind::LinuxFull => HardwareProfile::edge_standard(),
    };
    profile.max_steps_per_turn = max_react_rounds.max(1);
    // Keep Ring 0 pinned budget aligned with orchestrator's active system_prompt_max ceiling.
    profile.pinned_budget_bytes = system_prompt_max.max(profile.pinned_budget_bytes);
    profile
}

/// Map Beetle's ingress classification to `edge_harness::WorkloadTier`.
pub const fn workload_tier_for_ingress(ingress: IngressKind) -> WorkloadTier {
    match ingress {
        IngressKind::User => WorkloadTier::Interactive,
        IngressKind::System => WorkloadTier::Ambient,
    }
}

/// Canonical single-source mapping from `Beetle::ToolEffectClass` to `edge_harness::EffectClass`.
pub const fn map_tool_effect_class(effect_class: ToolEffectClass) -> EffectClass {
    match effect_class {
        ToolEffectClass::LocalPure
        | ToolEffectClass::ReadOnly
        | ToolEffectClass::ConfigRead
        | ToolEffectClass::NetworkSearch
        | ToolEffectClass::HardwareRead
        | ToolEffectClass::Diagnostic
        | ToolEffectClass::HostInspection => EffectClass::PureRead,
        ToolEffectClass::PersistentStateWrite
        | ToolEffectClass::StorageWrite
        | ToolEffectClass::ConfigWrite => EffectClass::IdempotentWrite,
        ToolEffectClass::VisibleOutbound
        | ToolEffectClass::HardwareActuation
        | ToolEffectClass::HostExecution
        | ToolEffectClass::SystemControl
        | ToolEffectClass::Admin => EffectClass::IrreversibleActuation,
    }
}

/// Canonical mapping from Beetle tool identity to `edge_harness::ActionTarget`
/// (`LocalTool` vs Linux `mlua` PTC `BatchProgram` vs `BeetleMatrix` `RemotePeer`).
pub fn map_tool_action_target(tool_name: &str) -> ActionTarget {
    if matches!(tool_name, "lua_query" | "lua_memory_query") {
        ActionTarget::BatchProgram
    } else if tool_name.starts_with("matrix_") || tool_name.starts_with("peer_") {
        ActionTarget::RemotePeer
    } else {
        ActionTarget::LocalTool
    }
}

/// Convert Beetle's policy-filtered `LlmToolSpec` slice into `edge_harness::ToolSpec`s.
pub fn build_harness_tool_specs(
    registry: &ToolRegistry,
    llm_specs: &[LlmToolSpec],
) -> Vec<HarnessToolSpec> {
    llm_specs
        .iter()
        .map(|spec| {
            let effect = registry
                .get(&spec.name)
                .map(|tool| map_tool_effect_class(tool.metadata().effect_class))
                .unwrap_or(EffectClass::PureRead);
            let target = map_tool_action_target(&spec.name);
            HarnessToolSpec::local(
                spec.name.clone(),
                spec.description.clone(),
                spec.parameters_json().to_string(),
            )
            .with_effect(effect)
            .with_target(target)
        })
        .collect()
}

/// Canonical single-source Ring-0 `SafetyRule` derived from `Beetle::ToolEffectClass`.
///
/// - `HardwareRead`: up to 2 automatic local bus micro-retries on `TransientIo` (zero LLM round-trip).
/// - `HardwareActuation`: capped at 4 physical actuations per turn to halt runaway relay/PWM loops.
/// - `SystemControl` / `Admin`: capped at 2 control mutations per turn.
pub const fn safety_rule_for_effect_class(effect_class: ToolEffectClass) -> SafetyRule {
    match effect_class {
        ToolEffectClass::HardwareRead => SafetyRule::noisy_sensor(2),
        ToolEffectClass::HardwareActuation => SafetyRule::max_calls(4),
        ToolEffectClass::SystemControl | ToolEffectClass::Admin => SafetyRule::max_calls(2),
        ToolEffectClass::LocalPure
        | ToolEffectClass::ReadOnly
        | ToolEffectClass::ConfigRead
        | ToolEffectClass::NetworkSearch
        | ToolEffectClass::Diagnostic
        | ToolEffectClass::HostInspection
        | ToolEffectClass::PersistentStateWrite
        | ToolEffectClass::StorageWrite
        | ToolEffectClass::ConfigWrite
        | ToolEffectClass::VisibleOutbound
        | ToolEffectClass::HostExecution => SafetyRule {
            max_calls_per_turn: 0,
            transient_retries: 0,
            require_approval: false,
        },
    }
}

/// Build the per-turn Ring-0 `SafetyPolicy` for all active tools in `llm_specs`.
pub fn build_harness_safety_policy(
    registry: &ToolRegistry,
    llm_specs: &[LlmToolSpec],
) -> SafetyPolicy {
    let mut policy = SafetyPolicy::default();
    for spec in llm_specs {
        if let Some(tool) = registry.get(&spec.name) {
            let rule = safety_rule_for_effect_class(tool.metadata().effect_class);
            if rule != SafetyRule::default() {
                policy = policy.with_rule(spec.name.clone(), rule);
            }
        }
    }
    policy
}
