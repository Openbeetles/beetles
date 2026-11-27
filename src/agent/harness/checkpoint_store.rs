//! Bounded volatile `TurnCheckpoint` registry for preempted turns (zero hot-path flash IO).
//! 被实时语音或资源高压抢占回合的有界内存断点注册表（严守 ESP 热路径零同步写盘红线）。

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use edge_harness::TurnCheckpoint;

/// Maximum concurrent preempted turn checkpoints retained in memory across chats.
pub const MAX_PREEMPTED_CHECKPOINTS: usize = 8;
/// Maximum age (seconds) before an unresumed preempted checkpoint expires.
pub const CHECKPOINT_TTL_SECS: u64 = 30 * 60;

#[derive(Clone, Debug)]
struct StoredCheckpoint {
    scope_key: String,
    saved_at_secs: u64,
    partial_visible_text: String,
    checkpoint: TurnCheckpoint,
}

/// Snapshot returned when resuming a preempted turn for `(channel, chat_id)`.
#[derive(Clone, Debug)]
pub struct ResumedTurnBundle {
    /// Previously accumulated visible text prior to preemption.
    pub partial_visible_text: String,
    /// Underlying side-effect-safe `edge_harness::TurnCheckpoint` (including `EffectReceipt`s).
    pub checkpoint: TurnCheckpoint,
}

#[derive(Default)]
struct CheckpointTable {
    entries: VecDeque<StoredCheckpoint>,
}

impl CheckpointTable {
    fn purge_expired(&mut self, now_secs: u64) {
        self.entries
            .retain(|entry| now_secs.saturating_sub(entry.saved_at_secs) <= CHECKPOINT_TTL_SECS);
    }

    fn put(
        &mut self,
        scope_key: String,
        partial_visible_text: String,
        checkpoint: TurnCheckpoint,
        now_secs: u64,
    ) {
        self.purge_expired(now_secs);
        self.entries.retain(|e| e.scope_key != scope_key);
        if self.entries.len() >= MAX_PREEMPTED_CHECKPOINTS {
            self.entries.pop_front();
        }
        self.entries.push_back(StoredCheckpoint {
            scope_key,
            saved_at_secs: now_secs,
            partial_visible_text,
            checkpoint,
        });
    }

    fn take(&mut self, scope_key: &str, now_secs: u64) -> Option<ResumedTurnBundle> {
        self.purge_expired(now_secs);
        let idx = self.entries.iter().position(|e| e.scope_key == scope_key)?;
        let stored = self.entries.remove(idx)?;
        Some(ResumedTurnBundle {
            partial_visible_text: stored.partial_visible_text,
            checkpoint: stored.checkpoint,
        })
    }

    fn has_active(&mut self, scope_key: &str, now_secs: u64) -> bool {
        self.purge_expired(now_secs);
        self.entries.iter().any(|e| e.scope_key == scope_key)
    }
}

static GLOBAL_CHECKPOINTS: OnceLock<Mutex<CheckpointTable>> = OnceLock::new();

fn table() -> &'static Mutex<CheckpointTable> {
    GLOBAL_CHECKPOINTS.get_or_init(|| Mutex::new(CheckpointTable::default()))
}

fn make_scope_key(channel: &str, chat_id: &str) -> String {
    let mut key = String::with_capacity(
        channel
            .len()
            .saturating_add(chat_id.len())
            .saturating_add(1),
    );
    key.push_str(channel);
    key.push(':');
    key.push_str(chat_id);
    key
}

/// Save a preempted `TurnCheckpoint` for `(channel, chat_id)` in bounded volatile memory.
pub fn save_preempted_checkpoint(
    channel: &str,
    chat_id: &str,
    partial_visible_text: String,
    checkpoint: TurnCheckpoint,
    now_secs: u64,
) {
    let mut guard = table().lock().unwrap_or_else(|e| e.into_inner());
    guard.put(
        make_scope_key(channel, chat_id),
        partial_visible_text,
        checkpoint,
        now_secs,
    );
}

/// Take and consume a pending non-expired `TurnCheckpoint` for `(channel, chat_id)`.
pub fn take_preempted_checkpoint(
    channel: &str,
    chat_id: &str,
    now_secs: u64,
) -> Option<ResumedTurnBundle> {
    let mut guard = table().lock().unwrap_or_else(|e| e.into_inner());
    guard.take(&make_scope_key(channel, chat_id), now_secs)
}

/// Check whether `(channel, chat_id)` currently holds a resumable preempted checkpoint.
pub fn has_preempted_checkpoint(channel: &str, chat_id: &str, now_secs: u64) -> bool {
    let mut guard = table().lock().unwrap_or_else(|e| e.into_inner());
    guard.has_active(&make_scope_key(channel, chat_id), now_secs)
}

#[cfg(test)]
pub fn clear_checkpoints_for_tests() {
    let mut guard = table().lock().unwrap_or_else(|e| e.into_inner());
    guard.entries.clear();
}
