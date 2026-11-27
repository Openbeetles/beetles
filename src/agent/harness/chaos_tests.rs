//! End-to-end Beetle OS + `edge-harness` governance, soul-pinning, and hardware chaos tests.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;
use crate::bus::IngressKind;
use crate::memory::MemorySystemKind;
use crate::tools::ToolEffectClass;
use edge_harness::{ChaosGuard, ScriptedModel, ScriptedStep};

struct MockSoulConstitutionalHook {
    soul_stack: &'static str,
    private_leak_token: &'static str,
}

impl HarnessHook for MockSoulConstitutionalHook {
    fn on_prepare(&mut self, ctx: &mut PrepareCtx<'_>) -> HookDirective {
        ctx.pinned_ring.clear();
        ctx.pinned_ring.push_str(self.soul_stack);
        ctx.turn_context
            .push_str("## SubjectState\nmode=steady_companion");
        HookDirective::Continue
    }

    fn before_commit(&mut self, reply: &mut String) -> HookDirective {
        if reply.contains(self.private_leak_token) {
            return HookDirective::ShortCircuitReply(
                "这部分属于受保护的内在私域边界，我先不直接展开。".into(),
            );
        }
        HookDirective::Continue
    }
}

#[test]
fn canonical_beetle_tool_effects_and_targets_map_to_harness_primitives() {
    assert_eq!(
        map_tool_effect_class(ToolEffectClass::ReadOnly),
        EffectClass::PureRead
    );
    assert_eq!(
        map_tool_effect_class(ToolEffectClass::HardwareRead),
        EffectClass::PureRead
    );
    assert_eq!(
        map_tool_effect_class(ToolEffectClass::ConfigWrite),
        EffectClass::IdempotentWrite
    );
    assert_eq!(
        map_tool_effect_class(ToolEffectClass::HardwareActuation),
        EffectClass::IrreversibleActuation
    );
    assert_eq!(
        map_tool_effect_class(ToolEffectClass::VisibleOutbound),
        EffectClass::IrreversibleActuation
    );
    assert_eq!(
        map_tool_action_target("lua_query"),
        ActionTarget::BatchProgram
    );
    assert_eq!(
        map_tool_action_target("lua_memory_query"),
        ActionTarget::BatchProgram
    );
    assert_eq!(
        map_tool_action_target("matrix_delegate"),
        ActionTarget::RemotePeer
    );
    assert_eq!(
        map_tool_action_target("gpio_control"),
        ActionTarget::LocalTool
    );
    assert_eq!(
        workload_tier_for_ingress(IngressKind::User),
        WorkloadTier::Interactive
    );
    assert_eq!(
        workload_tier_for_ingress(IngressKind::System),
        WorkloadTier::Ambient
    );
}

#[test]
fn esp_compact_and_linux_full_profiles_honor_tier_budgets() {
    let esp = hardware_profile_for_system(MemorySystemKind::EspCompact, 10, 8192);
    let linux = hardware_profile_for_system(MemorySystemKind::LinuxFull, 10, 24576);
    assert_eq!(esp.max_steps_per_turn, 10);
    assert_eq!(esp.pinned_budget_bytes, 8192);
    assert!(esp.working_budget_bytes < linux.working_budget_bytes);
    assert!(esp.post_turn_quiet_ms > linux.post_turn_quiet_ms);
}

#[test]
fn soul_constitutional_ring0_stays_pinned_across_masked_esp_tool_rounds_and_privacy_gate() {
    let soul_stack =
        "SOUL_CORE: self_authored_core -> relationship_constitution -> persona_priority";
    let bulky_payload = format!("{{\"sensor_dump\":\"{}\"}}", "A".repeat(1400));
    let model = ScriptedModel::new([
        ScriptedStep::calls(vec![ActionCall {
            id: "s1".into(),
            name: "i2c_read".into(),
            arguments: "{}".into(),
        }]),
        ScriptedStep::calls(vec![ActionCall {
            id: "s2".into(),
            name: "i2c_read".into(),
            arguments: "{}".into(),
        }]),
        ScriptedStep::text("Raw private_garden_raw_secret leaked"),
    ]);

    let profile = hardware_profile_for_system(MemorySystemKind::EspCompact, 10, 6144);
    let mut harness = Harness::builder(model)
        .profile(profile)
        .hook(MockSoulConstitutionalHook {
            soul_stack,
            private_leak_token: "private_garden_raw_secret",
        })
        .with_tool(
            HarnessToolSpec::local("i2c_read", "Read I2C bus", "{}"),
            move |_| Ok(bulky_payload.clone()),
        )
        .build();

    let TurnOutcome::Completed { reply, metrics, .. } = harness.run_user_turn("读传感器并谈谈私域")
    else {
        panic!("expected governed completion");
    };
    assert_eq!(reply, "这部分属于受保护的内在私域边界，我先不直接展开。");
    assert!(metrics.context_compactions >= 1);
    for seen_system in harness.model().seen_system_prompts() {
        assert!(seen_system.starts_with(soul_stack));
        assert!(seen_system.contains("mode=steady_companion"));
    }

    // Verify single PrimaryCommitted invariant on BlackboxTape (zero double-reply).
    let primary_commits = harness
        .tape()
        .entries()
        .iter()
        .filter(|e| matches!(e, TapeEntry::Event(HarnessEvent::PrimaryCommitted { .. })))
        .count();
    assert_eq!(primary_commits, 1);
}

#[test]
fn chaos_voice_preempt_and_resume_never_replays_irreversible_hardware_actuation() {
    let gpio_pulses = Arc::new(AtomicUsize::new(0));
    let pulse_ref = Arc::clone(&gpio_pulses);
    let chaos = ChaosGuard::new().inject_irq_on_poll(1, Irq::Preempt(PreemptReason::RealtimeAudio));
    let model = ScriptedModel::new([
        ScriptedStep::calls(vec![ActionCall {
            id: "gpio-1".into(),
            name: "drive_gpio".into(),
            arguments: "{\"pin\":4,\"high\":true}".into(),
        }]),
        ScriptedStep::calls(vec![ActionCall {
            id: "gpio-1".into(),
            name: "drive_gpio".into(),
            arguments: "{\"pin\":4,\"high\":true}".into(),
        }]),
        ScriptedStep::text("GPIO 4已安全触发一次。"),
    ]);

    let mut harness = Harness::builder(model)
        .profile(hardware_profile_for_system(
            MemorySystemKind::EspCompact,
            10,
            6144,
        ))
        .guard(chaos)
        .with_tool(
            HarnessToolSpec::local("drive_gpio", "Drive GPIO output", "{}")
                .with_effect(map_tool_effect_class(ToolEffectClass::HardwareActuation)),
            move |_| {
                pulse_ref.fetch_add(1, Ordering::SeqCst);
                Ok("{\"driven\":true}".into())
            },
        )
        .build();

    let TurnOutcome::Preempted { checkpoint, .. } = harness.run_user_turn("触发门禁继电器")
    else {
        panic!("expected voice preemption checkpoint");
    };
    assert_eq!(gpio_pulses.load(Ordering::SeqCst), 1);

    let TurnOutcome::Completed { reply, .. } = harness.resume_checkpoint(checkpoint) else {
        panic!("expected clean resume");
    };
    assert_eq!(reply, "GPIO 4已安全触发一次。");
    assert_eq!(gpio_pulses.load(Ordering::SeqCst), 1);
}

#[test]
fn checkpoint_store_persists_preempted_bundle_and_resumes_without_duplicate_actuation() {
    clear_checkpoints_for_tests();
    let pulses = Arc::new(AtomicUsize::new(0));
    let pulse_ref = Arc::clone(&pulses);
    let chaos = ChaosGuard::new().inject_irq_on_poll(1, Irq::Preempt(PreemptReason::RealtimeAudio));
    let model = ScriptedModel::new([
        ScriptedStep::calls(vec![ActionCall {
            id: "act-9".into(),
            name: "buzzer_beep".into(),
            arguments: "{}".into(),
        }]),
        ScriptedStep::calls(vec![ActionCall {
            id: "act-9".into(),
            name: "buzzer_beep".into(),
            arguments: "{}".into(),
        }]),
        ScriptedStep::text("语音结束后已自动续跑完成，蜂鸣器未重复触发。"),
    ]);

    let mut harness = Harness::builder(model)
        .profile(hardware_profile_for_system(
            MemorySystemKind::EspCompact,
            10,
            6144,
        ))
        .guard(chaos)
        .with_tool(
            HarnessToolSpec::local("buzzer_beep", "Trigger buzzer", "{}")
                .with_effect(EffectClass::IrreversibleActuation),
            move |_| {
                pulse_ref.fetch_add(1, Ordering::SeqCst);
                Ok("{\"beeped\":true}".into())
            },
        )
        .build();

    let TurnOutcome::Preempted { checkpoint, .. } = harness.run_user_turn("提醒我一下") else {
        panic!("expected preemption");
    };
    save_preempted_checkpoint(
        "qq_channel",
        "chat-resume-1",
        "正在处理...".into(),
        checkpoint,
        100,
    );
    assert!(has_preempted_checkpoint("qq_channel", "chat-resume-1", 105));

    let bundle = take_preempted_checkpoint("qq_channel", "chat-resume-1", 110)
        .expect("checkpoint bundle should be retrieved");
    assert_eq!(bundle.partial_visible_text, "正在处理...");
    assert!(!has_preempted_checkpoint(
        "qq_channel",
        "chat-resume-1",
        111
    ));

    let TurnOutcome::Completed { reply, .. } = harness.resume_checkpoint(bundle.checkpoint) else {
        panic!("expected resumed completion");
    };
    assert_eq!(reply, "语音结束后已自动续跑完成，蜂鸣器未重复触发。");
    assert_eq!(pulses.load(Ordering::SeqCst), 1);
}

struct DummyTool {
    name: &'static str,
}

impl crate::tools::Tool for DummyTool {
    fn name(&self) -> &'static str {
        self.name
    }
    fn description(&self) -> &'static str {
        "dummy hardware tool"
    }
    fn schema(&self) -> &str {
        r#"{"type":"object","properties":{"pin":{"type":"integer"}}}"#
    }
    fn execute(
        &self,
        args: &str,
        _ctx: &mut dyn crate::tools::ToolContext,
    ) -> crate::error::Result<String> {
        Ok(format!("{{\"tool\":\"{}\",\"args\":{args}}}", self.name))
    }
}

struct OfflineToolContext;

impl crate::tools::ToolContext for OfflineToolContext {
    fn get_with_headers(
        &mut self,
        _url: &str,
        _headers: &[(&str, &str)],
    ) -> crate::error::Result<(u16, crate::platform::ResponseBody)> {
        Err(crate::error::Error::config("test", "offline"))
    }
    fn post_with_headers(
        &mut self,
        _url: &str,
        _headers: &[(&str, &str)],
        _body: &[u8],
    ) -> crate::error::Result<(u16, crate::platform::ResponseBody)> {
        Err(crate::error::Error::config("test", "offline"))
    }
    fn user_locale(&self) -> crate::i18n::Locale {
        crate::i18n::Locale::default()
    }
}

#[test]
fn single_source_safety_policy_and_lock_free_metrics_ledger_work_end_to_end() {
    assert_eq!(
        safety_rule_for_effect_class(ToolEffectClass::HardwareRead),
        SafetyRule::noisy_sensor(2)
    );
    assert_eq!(
        safety_rule_for_effect_class(ToolEffectClass::HardwareActuation),
        SafetyRule::max_calls(4)
    );
    assert_eq!(
        safety_rule_for_effect_class(ToolEffectClass::SystemControl),
        SafetyRule::max_calls(2)
    );
    assert_eq!(
        safety_rule_for_effect_class(ToolEffectClass::ReadOnly),
        SafetyRule::default()
    );

    let before = crate::metrics::snapshot();
    crate::metrics::record_harness_turn_telemetry(crate::metrics::HarnessTurnTelemetry {
        preempted: true,
        resumed_checkpoint: true,
        local_retries_executed: 2,
        safety_denials: 1,
        context_compactions: 3,
        footprint_bytes: 4096,
        blackbox_events: 9,
    });
    let after = crate::metrics::snapshot();
    assert_eq!(
        after.harness_preemptions_total,
        before.harness_preemptions_total + 1
    );
    assert_eq!(
        after.harness_checkpoints_resumed_total,
        before.harness_checkpoints_resumed_total + 1
    );
    assert_eq!(
        after.harness_local_retries_total,
        before.harness_local_retries_total + 2
    );
    assert_eq!(
        after.harness_safety_denials_total,
        before.harness_safety_denials_total + 1
    );
    assert_eq!(
        after.harness_context_compactions_total,
        before.harness_context_compactions_total + 3
    );
    assert_eq!(after.harness_footprint_last_bytes, 4096);
    assert!(after.harness_footprint_max_bytes >= 4096);
    assert_eq!(after.harness_blackbox_events_last, 9);
    assert!(after
        .to_baseline_log_line()
        .contains("harness_local_retry="));
}

#[test]
fn beetle_mcp_node_and_peer_bridge_enforce_policy_and_round_trip_hardware_tools() {
    use crate::tools::{
        ToolCatalogAuthority, ToolLlmVisibility, ToolPolicyContext, ToolProtocolAuthority,
        ToolProtocolContract, ToolRegistry,
    };

    let mut catalog = ToolCatalogAuthority::default();
    catalog.insert("i2c_bme280", ToolLlmVisibility::user_and_system());
    catalog.insert("internal_secret_op", ToolLlmVisibility::internal_only());
    let mut proto = ToolProtocolAuthority::default();
    proto.insert("i2c_bme280", ToolProtocolContract::structured_object_json());
    proto.insert(
        "internal_secret_op",
        ToolProtocolContract::structured_object_json(),
    );

    let mut registry = ToolRegistry::new()
        .with_llm_catalog_authority(Arc::new(catalog))
        .with_tool_protocol_authority(Arc::new(proto));
    registry.register(Box::new(DummyTool { name: "i2c_bme280" }));
    registry.register(Box::new(DummyTool {
        name: "internal_secret_op",
    }));

    let user_policy = ToolPolicyContext::new(IngressKind::User, "qq_channel");
    let (peer, discovered_specs) = McpPeerBridge::connect_and_discover(|req: &[u8]| {
        let mut ctx = OfflineToolContext;
        Ok(BeetleMcpNode::handle_governed_frame(
            "esp32-sensor-satellite",
            &registry,
            &user_policy,
            &mut ctx,
            req,
        ))
    })
    .expect("MCP discovery should succeed");

    // Only user-visible tools are advertised over MCP-Lite; internal_only stays hidden.
    assert_eq!(discovered_specs.len(), 1);
    assert_eq!(discovered_specs[0].name, "i2c_bme280");
    assert_eq!(discovered_specs[0].target, ActionTarget::RemotePeer);

    let out = peer
        .call_remote_tool("mcp-1", "i2c_bme280", "{\"pin\":21}")
        .expect("governed MCP call should succeed");
    assert!(out.contains("\"tool\":\"i2c_bme280\""));

    // Attempting to invoke an unexposed internal tool directly over MCP is rejected by policy!
    let denied = peer.call_remote_tool("mcp-2", "internal_secret_op", "{}");
    assert!(denied.is_err());
}
