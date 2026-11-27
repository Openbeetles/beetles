//! Beetle OS `HardwareGuard` implementation bridging TWDT, voice-exclusive IRQ, and orchestrator SRAM admission.
//! 桥接任务看门狗、实时语音独占抢占与 orchestrator 内存准入的硬件守卫。

use crate::orchestrator::admission::LlmDecision;
use crate::orchestrator::PressureLevel;
use edge_harness::{HardwareGuard, Irq, PreemptReason, WorkloadTier};

/// Hardware/runtime guard wiring Beetle's single `agent_loop` plane into `edge_harness`.
pub struct BeetleHardwareGuard<'a> {
    channel: &'a str,
}

impl<'a> BeetleHardwareGuard<'a> {
    /// Construct a guard scoped to the active message channel.
    pub const fn new(channel: &'a str) -> Self {
        Self { channel }
    }
}

impl HardwareGuard for BeetleHardwareGuard<'_> {
    fn kick_watchdog(&mut self) {
        crate::platform::task_wdt::feed_current_task();
    }

    fn poll_irq(&mut self, _tier: WorkloadTier) -> Option<Irq> {
        // Non-voice turns must yield immediately at step boundaries when realtime
        // voice enters voice-exclusive transport mode so TLS/SRAM are never contested.
        if self.channel != crate::CHANNEL_VOICE && crate::state::voice_exclusive_active() {
            return Some(Irq::Preempt(PreemptReason::RealtimeAudio));
        }
        None
    }

    fn admit_step(&mut self, _tier: WorkloadTier, step_index: u8) -> Result<(), PreemptReason> {
        if step_index == 0 {
            return Ok(());
        }
        match crate::orchestrator::refresh_heap_if_stale() {
            PressureLevel::Normal => Ok(()),
            PressureLevel::Cautious | PressureLevel::Critical => {
                match crate::orchestrator::can_call_llm_for_channel_pub(self.channel) {
                    LlmDecision::Proceed => Ok(()),
                    LlmDecision::RetryLater { .. } | LlmDecision::Degrade { .. } => {
                        Err(PreemptReason::ResourceCritical)
                    }
                }
            }
        }
    }
}
