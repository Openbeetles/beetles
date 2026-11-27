//! Beetle OS integration layer over the standalone upstream `edge-harness` microkernel.
//! 甲壳虫 (Beetle OS) 接入独立上游 `edge-harness` 硬件微内核的护城河适配层。

mod checkpoint_store;
mod guard;
mod mapping;
mod mcp_bridge;

#[cfg(test)]
mod chaos_tests;

#[cfg(test)]
pub use checkpoint_store::clear_checkpoints_for_tests;
pub use checkpoint_store::{
    has_preempted_checkpoint, save_preempted_checkpoint, take_preempted_checkpoint,
    ResumedTurnBundle, CHECKPOINT_TTL_SECS, MAX_PREEMPTED_CHECKPOINTS,
};

pub use edge_harness::{
    ActionCall, ActionDispatcher, ActionTarget, ActuationOutcome, BlackboxTape, EffectClass,
    EffectReceipt, FootprintReport, HardwareGuard, HardwareProfile, Harness, HarnessBuilder,
    HarnessEvent, HarnessHook, HookDirective, Irq, McpDeviceServer, McpRemoteClient, McpTransport,
    ModelProvider, PreemptReason, PrepareCtx, Role, SafetyPolicy, SafetyRule, SamplingFault,
    SamplingRequest, SamplingResponse, TapeEntry, ToolFault, ToolSpec as HarnessToolSpec,
    TurnCheckpoint, TurnFault, TurnMetrics, TurnOutcome, WorkloadTier,
};
pub use guard::BeetleHardwareGuard;
pub use mapping::{
    build_harness_safety_policy, build_harness_tool_specs, hardware_profile_for_system,
    map_tool_action_target, map_tool_effect_class, safety_rule_for_effect_class,
    workload_tier_for_ingress,
};
pub use mcp_bridge::{BeetleMcpNode, LazyPlatformToolContext, McpPeerBridge};
