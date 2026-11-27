use super::*;

/// 将文本按 UTF-8 边界追加到 dst，确保总字节不超过 max_bytes。
/// 返回 true 表示本次发生截断（达到上限）。
pub(super) fn push_bounded_utf8(dst: &mut String, text: &str, max_bytes: usize) -> bool {
    if dst.len() >= max_bytes {
        return true;
    }
    let remain = max_bytes - dst.len();
    if text.len() <= remain {
        dst.push_str(text);
        return false;
    }
    let mut end = 0usize;
    for (i, ch) in text.char_indices() {
        let next = i + ch.len_utf8();
        if next > remain {
            break;
        }
        end = next;
    }
    if end > 0 {
        dst.push_str(&text[..end]);
    }
    true
}

/// 对 (tool_name, args) 做稳定哈希，用于重复工具调用检测。
pub(super) fn hash_tool_call(name: &str, args: &str) -> u64 {
    let mut h = DefaultHasher::new();
    name.hash(&mut h);
    0x9e37_79b9_7f4a_7c15u64.hash(&mut h);
    args.hash(&mut h);
    h.finish()
}

pub(super) fn tool_result_status_attr(call_failed: bool) -> &'static str {
    if call_failed {
        "error"
    } else {
        "ok"
    }
}

pub(super) fn failure_kind_attr(
    failure_kind: Option<crate::agent::tool_outcome::ToolFailureKind>,
) -> Option<&'static str> {
    failure_kind
        .map(|kind| crate::agent::workflow_outcome_kind_from_tool_failure_kind(kind).as_str())
}

pub(super) struct ToolResultBlock<'a> {
    pub(super) call_id: &'a str,
    pub(super) tool_name: &'a str,
    pub(super) status: &'a str,
    pub(super) failure: Option<&'a str>,
    pub(super) repeat_count: usize,
    pub(super) content: &'a str,
}

pub(super) fn append_tool_result_block(
    dst: &mut String,
    block: ToolResultBlock<'_>,
    max_bytes: usize,
) -> bool {
    if push_bounded_utf8(dst, "<tool_result id=\"", max_bytes)
        || push_bounded_utf8(dst, block.call_id, max_bytes)
        || push_bounded_utf8(dst, "\" tool=\"", max_bytes)
        || push_bounded_utf8(dst, block.tool_name, max_bytes)
        || push_bounded_utf8(dst, "\" status=\"", max_bytes)
        || push_bounded_utf8(dst, block.status, max_bytes)
    {
        return true;
    }
    if let Some(failure) = block.failure {
        if push_bounded_utf8(dst, "\" failure=\"", max_bytes)
            || push_bounded_utf8(dst, failure, max_bytes)
        {
            return true;
        }
    }
    if block.repeat_count > 1 {
        let repeat_attr = block.repeat_count.to_string();
        if push_bounded_utf8(dst, "\" repeat_count=\"", max_bytes)
            || push_bounded_utf8(dst, &repeat_attr, max_bytes)
        {
            return true;
        }
    }
    push_bounded_utf8(dst, "\">\n", max_bytes)
        || push_bounded_utf8(dst, block.content, max_bytes)
        || push_bounded_utf8(dst, "\n</tool_result>", max_bytes)
}

pub(super) fn append_surface_evidence_block(
    dst: &mut String,
    reply_surface: ReplySurface,
    evidence_lines: &[String],
    omitted_count: usize,
    max_bytes: usize,
) -> bool {
    if evidence_lines.is_empty() {
        return false;
    }
    let Some(authority) = reply_surface.evidence_authority() else {
        return false;
    };
    let mut open_tag = String::with_capacity(96);
    let _ = writeln!(
        &mut open_tag,
        "<surface_evidence surface=\"{}\" authority=\"{}\">",
        reply_surface.as_str(),
        authority
    );
    if push_bounded_utf8(dst, open_tag.as_str(), max_bytes) {
        return true;
    }
    for line in evidence_lines {
        if push_bounded_utf8(dst, line, max_bytes) || push_bounded_utf8(dst, "\n", max_bytes) {
            return true;
        }
    }
    if omitted_count > 0 {
        let mut more = String::with_capacity(56);
        let mut count_buf = [0u8; 20];
        more.push_str("- [more] ");
        more.push_str(usize_to_decimal_buf(&mut count_buf, omitted_count));
        more.push_str(" additional successful tool result(s)");
        if push_bounded_utf8(dst, &more, max_bytes) || push_bounded_utf8(dst, "\n", max_bytes) {
            return true;
        }
    }
    push_bounded_utf8(dst, "</surface_evidence>", max_bytes)
}

pub(super) fn render_surface_evidence_block(
    reply_surface: ReplySurface,
    evidence_lines: &[String],
    omitted_count: usize,
) -> String {
    let estimated = evidence_lines.iter().map(String::len).sum::<usize>() + 96;
    let mut out = String::with_capacity(estimated);
    let _ = append_surface_evidence_block(
        &mut out,
        reply_surface,
        evidence_lines,
        omitted_count,
        usize::MAX,
    );
    out
}

pub(super) fn append_memory_grounding_block(
    dst: &mut String,
    grounding: &str,
    max_bytes: usize,
) -> bool {
    push_bounded_utf8(dst, "<memory_grounding>\n", max_bytes)
        || push_bounded_utf8(dst, grounding, max_bytes)
        || push_bounded_utf8(dst, "\n</memory_grounding>", max_bytes)
}

pub(super) fn render_memory_grounding_block(grounding: &str) -> String {
    let mut out = String::with_capacity(grounding.len().saturating_add(48));
    let _ = append_memory_grounding_block(&mut out, grounding, usize::MAX);
    out
}

pub(super) fn clone_bounded_utf8(input: &str, max_bytes: usize) -> (String, bool) {
    let mut out = String::with_capacity(input.len().min(max_bytes));
    let truncated = push_bounded_utf8(&mut out, input, max_bytes);
    (out, truncated)
}

pub(super) fn append_rendered_tool_section(
    dst: &mut String,
    section: &str,
    max_bytes: usize,
) -> bool {
    if section.is_empty() {
        return false;
    }
    let mut truncated = false;
    if !dst.ends_with('\n') {
        truncated |= push_bounded_utf8(dst, "\n", max_bytes);
    }
    truncated || push_bounded_utf8(dst, section, max_bytes)
}

pub(super) fn assemble_tool_round_user_message(
    raw_results: &str,
    raw_results_truncated: bool,
    evidence_block: Option<&str>,
    memory_block: Option<&str>,
    max_bytes: usize,
) -> (String, bool) {
    let evidence_reserve = evidence_block
        .map(|block| block.len().min(TOOL_EVIDENCE_RESERVED_BYTES))
        .unwrap_or(0);
    let (mut memory, mut memory_truncated) = memory_block
        .map(|block| clone_bounded_utf8(block, TOOL_MEMORY_GROUNDING_MAX_BYTES))
        .unwrap_or_else(|| (String::new(), false));

    let mut raw_budget = max_bytes.saturating_sub(
        evidence_reserve
            .saturating_add(memory.len())
            .saturating_add(TOOL_RESULTS_TRUNCATED_MARKER.len()),
    );
    if raw_budget < TOOL_RESULT_RAW_MIN_BYTES {
        if !memory.is_empty() {
            let shrink = (TOOL_RESULT_RAW_MIN_BYTES - raw_budget).min(memory.len());
            let target = memory.len().saturating_sub(shrink);
            let (bounded, truncated) = clone_bounded_utf8(memory.as_str(), target);
            memory = bounded;
            memory_truncated |= truncated || shrink > 0;
        }
        raw_budget = max_bytes.saturating_sub(
            evidence_reserve
                .saturating_add(memory.len())
                .saturating_add(TOOL_RESULTS_TRUNCATED_MARKER.len()),
        );
    }
    raw_budget = raw_budget.max(TOOL_RESULTS_PREFIX.len());

    let (mut out, raw_truncated) = clone_bounded_utf8(raw_results, raw_budget);
    let mut truncated = raw_results_truncated || raw_truncated || memory_truncated;

    if let Some(block) = evidence_block {
        truncated |= append_rendered_tool_section(&mut out, block, max_bytes);
    }
    if !memory.is_empty() {
        truncated |= append_rendered_tool_section(&mut out, memory.as_str(), max_bytes);
    }
    if truncated && out.len() < max_bytes {
        let _ = push_bounded_utf8(&mut out, TOOL_RESULTS_TRUNCATED_MARKER, max_bytes);
    }
    (out, truncated)
}

pub(super) fn build_memory_grounding_text(
    summary_text: Option<&str>,
    long_term_memory_text: Option<&str>,
) -> Option<String> {
    let mut out = String::new();
    if let Some(summary) = summary_text
        .map(str::trim)
        .filter(|summary| !summary.is_empty())
    {
        let preview = truncate_content_to_max(summary, MEMORY_GROUNDING_SUMMARY_PREVIEW_CHARS);
        let _ = writeln!(out, "[summary] {}", preview.as_ref());
    }
    if let Some(long_term) = long_term_memory_text {
        let bullets = extract_long_term_memory_bullets(long_term);
        if !bullets.is_empty() {
            let joined = bullets.join(" | ");
            let preview =
                truncate_content_to_max(&joined, MEMORY_GROUNDING_LONG_TERM_PREVIEW_CHARS);
            let _ = writeln!(out, "[long_term] {}", preview.as_ref());
        }
    }
    let trimmed = out.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

pub(super) fn extract_long_term_memory_bullets(block: &str) -> Vec<String> {
    let mut bullets = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("- ") {
            continue;
        }
        bullets.push(trimmed.to_string());
        if bullets.len() >= 3 {
            break;
        }
    }
    bullets
}

pub(super) fn extract_tag_attr<'a>(line: &'a str, attr: &str) -> Option<&'a str> {
    let mut search_from = 0usize;
    let bytes = line.as_bytes();
    while let Some(pos) = line[search_from..].find(attr) {
        let start = search_from + pos;
        let after = start + attr.len();
        if bytes.get(after) == Some(&b'=') && bytes.get(after + 1) == Some(&b'"') {
            let value_start = after + 2;
            let remain = &line[value_start..];
            let end = remain.find('"')?;
            return Some(&remain[..end]);
        }
        search_from = after;
    }
    None
}

pub(super) fn append_tool_result_summary_header(
    out: &mut String,
    call_id: &str,
    tool_name: &str,
    status: &str,
    failure: Option<&str>,
    repeat_count: Option<&str>,
) {
    out.push('[');
    out.push_str(call_id);
    out.push_str("] ");
    out.push_str(tool_name);
    out.push_str(" status=");
    out.push_str(status);
    if let Some(failure) = failure {
        out.push_str(" failure=");
        out.push_str(failure);
    }
    if let Some(repeat_count) = repeat_count {
        out.push_str(" repeat=");
        out.push_str(repeat_count);
    }
    out.push_str(": ");
}

/// 将早期轮次的工具结果压缩为「预览 + 总字节数」摘要，保留语义锚点、不丢轮次结构。
pub(super) fn summarize_tool_results(content: &str) -> String {
    let body = content.strip_prefix(TOOL_RESULTS_PREFIX).unwrap_or(content);
    let mut out = String::with_capacity(512);
    out.push_str("Tool results (prior round):\n");
    let mut wrote_any = false;
    let mut lines = body.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with("<tool_result ") {
            let call_id = extract_tag_attr(line, "id").unwrap_or("unknown");
            let tool_name = extract_tag_attr(line, "tool").unwrap_or("unknown");
            let status = extract_tag_attr(line, "status").unwrap_or("unknown");
            let failure = extract_tag_attr(line, "failure");
            let repeat_count = extract_tag_attr(line, "repeat_count");
            let mut block_body = String::new();
            for next in lines.by_ref() {
                if next == "</tool_result>" {
                    break;
                }
                if !block_body.is_empty() {
                    block_body.push('\n');
                }
                block_body.push_str(next);
            }
            let preview = build_tool_result_preview(&block_body);
            let mut header = String::with_capacity(
                call_id
                    .len()
                    .saturating_add(tool_name.len())
                    .saturating_add(status.len())
                    .saturating_add(failure.map_or(0, str::len))
                    .saturating_add(repeat_count.map_or(0, str::len))
                    .saturating_add(32),
            );
            append_tool_result_summary_header(
                &mut header,
                call_id,
                tool_name,
                status,
                failure,
                repeat_count,
            );
            if block_body.chars().count() <= TOOL_RESULT_PREVIEW_CHARS {
                let _ = writeln!(out, "{header}{preview}");
            } else {
                let _ = writeln!(out, "{header}{}[{} bytes total]", preview, block_body.len());
            }
            wrote_any = true;
            continue;
        }
        if line == "<tool_round_guidance>" {
            for next in lines.by_ref() {
                if next == "</tool_round_guidance>" {
                    break;
                }
            }
            continue;
        }
        if line.starts_with("<surface_evidence ") {
            let surface = extract_tag_attr(line, "surface").unwrap_or("unknown");
            let authority = extract_tag_attr(line, "authority").unwrap_or("unknown");
            let _ = writeln!(out, "[surface={} authority={}]", surface, authority);
            for next in lines.by_ref() {
                if next == "</surface_evidence>" {
                    break;
                }
                let trimmed = next.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let _ = writeln!(
                    out,
                    "[evidence] {}",
                    build_tool_evidence_preview(trimmed).unwrap_or_default()
                );
            }
            wrote_any = true;
            continue;
        }
        if line == "<tool_evidence_summary>" {
            for next in lines.by_ref() {
                if next == "</tool_evidence_summary>" {
                    break;
                }
                let trimmed = next.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let _ = writeln!(
                    out,
                    "[evidence] {}",
                    build_tool_evidence_preview(trimmed).unwrap_or_default()
                );
                wrote_any = true;
            }
            continue;
        }
        if line == "<memory_grounding>" {
            let mut memory = String::new();
            for next in lines.by_ref() {
                if next == "</memory_grounding>" {
                    break;
                }
                let trimmed = next.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if !memory.is_empty() {
                    memory.push(' ');
                }
                memory.push_str(trimmed);
            }
            let _ = writeln!(
                out,
                "[memory] {}",
                truncate_content_to_max(&memory, 180).as_ref()
            );
            wrote_any = true;
            continue;
        }
        if let Some(idx) = line.find("]: ") {
            let id_part = &line[..idx + 3];
            let first_val = &line[idx + 3..];
            let mut block_body = String::new();
            block_body.push_str(first_val);
            let mut total_bytes = first_val.len();
            while let Some(next) = lines.peek().copied() {
                if next.contains("]: ") && next.starts_with('[') {
                    break;
                }
                total_bytes = total_bytes.saturating_add(1).saturating_add(next.len());
                block_body.push('\n');
                block_body.push_str(next);
                let _ = lines.next();
            }
            let preview = build_tool_result_preview(&block_body);
            if block_body.chars().count() > TOOL_RESULT_PREVIEW_CHARS {
                let _ = writeln!(out, "{}{}[{} bytes total]", id_part, preview, total_bytes);
            } else {
                let _ = writeln!(out, "{}{}", id_part, preview);
            }
            wrote_any = true;
        }
    }
    if !wrote_any {
        let _ = writeln!(out, "[{} bytes total, format not parsed]", body.len());
    }
    out
}

pub(super) fn take_suffix_chars(text: &str, max_chars: usize) -> &str {
    if max_chars == 0 {
        return "";
    }
    let total_chars = text.chars().count();
    if total_chars <= max_chars {
        return text;
    }
    let keep_from = total_chars.saturating_sub(max_chars);
    match text.char_indices().nth(keep_from) {
        Some((idx, _)) => &text[idx..],
        None => text,
    }
}

pub(super) fn collapse_inline_whitespace(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut normalized = String::with_capacity(trimmed.len().min(256));
    let mut pending_space = false;
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            pending_space = !normalized.is_empty();
            continue;
        }
        if pending_space {
            normalized.push(' ');
            pending_space = false;
        }
        normalized.push(ch);
    }
    if normalized.is_empty() {
        return None;
    }
    Some(normalized)
}

pub(super) fn build_head_tail_preview(
    text: &str,
    max_chars: usize,
    tail_chars: usize,
) -> Option<String> {
    let normalized = collapse_inline_whitespace(text)?;
    let total_chars = normalized.chars().count();
    if total_chars <= max_chars {
        return Some(normalized);
    }
    let head_chars = max_chars
        .saturating_sub(tail_chars)
        .saturating_sub(5)
        .max(1);
    let head = truncate_content_to_max(&normalized, head_chars).into_owned();
    let tail = take_suffix_chars(&normalized, tail_chars);
    Some(format!("{head} ... {tail}"))
}

pub(super) fn build_tool_result_preview(text: &str) -> String {
    build_head_tail_preview(text, TOOL_RESULT_PREVIEW_CHARS, TOOL_RESULT_TAIL_CHARS)
        .unwrap_or_default()
}

pub(super) fn build_tool_evidence_preview(text: &str) -> Option<String> {
    build_head_tail_preview(text, TOOL_EVIDENCE_PREVIEW_CHARS, TOOL_EVIDENCE_TAIL_CHARS)
}

pub(super) fn build_assistant_compact_preview(text: &str) -> Option<String> {
    build_head_tail_preview(
        text,
        ASSISTANT_COMPACT_PREVIEW_CHARS,
        ASSISTANT_COMPACT_TAIL_CHARS,
    )
}

pub(super) fn build_tool_evidence_line(
    call_id: &str,
    tool_name: &str,
    content: &str,
) -> Option<String> {
    let preview = build_tool_evidence_preview(content)?;
    Some(format!("- [{call_id}] {tool_name}: {preview}"))
}

/// 滑动窗口：保留最近 `REACT_FULL_MSGS_KEPT` 条 ReAct 追加消息完整，更早的 assistant / tool 结果做机械摘要。
pub(super) fn compact_early_tool_rounds(messages: &mut [Message], initial_count: usize) {
    let react_start = initial_count;
    let react_end = messages.len();
    let react_count = react_end.saturating_sub(react_start);
    if react_count <= REACT_FULL_MSGS_KEPT {
        return;
    }
    let compact_end = react_end - REACT_FULL_MSGS_KEPT;
    for msg in messages[react_start..compact_end].iter_mut() {
        if msg.content.starts_with(TOOL_RESULTS_PREFIX) && msg.content.len() > 128 {
            let s = summarize_tool_results(&msg.content);
            msg.content = s;
        } else if msg.role.as_ref() == "assistant" && msg.content.len() > 200 {
            if let Some(preview) = build_assistant_compact_preview(&msg.content) {
                if preview.chars().count() < msg.content.chars().count() {
                    msg.content = preview;
                    msg.content.push_str(" [compressed]");
                }
            }
        }
    }
}
