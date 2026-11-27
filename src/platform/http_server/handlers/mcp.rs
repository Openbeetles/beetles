//! `POST /api/mcp`：基于 `BeetleMcpNode` 的受鉴权 JSON-RPC 2.0 硬件外设端点。
//! Governed MCP-Lite JSON-RPC 2.0 endpoint exposing authorized device tools.

use super::HandlerContext;
use crate::agent::harness::{BeetleMcpNode, LazyPlatformToolContext};
use crate::bus::IngressKind;
use crate::i18n::locale_from_store;
use crate::tools::ToolPolicyContext;

/// Handle a single MCP JSON-RPC 2.0 request frame against the device's governed `ToolRegistry`.
pub fn post_frame(ctx: &HandlerContext, request_body: &str) -> Vec<u8> {
    let locale = locale_from_store(ctx.config_store.as_ref());
    let cfg = ctx.config();
    let mut tool_ctx = LazyPlatformToolContext::new(ctx.platform.as_ref(), &cfg, locale);
    let policy = ToolPolicyContext::new(IngressKind::User, "mcp_http");
    let node_name = format!("beetle-{}", ctx.board_id);
    BeetleMcpNode::handle_governed_frame(
        &node_name,
        ctx.tool_registry.as_ref(),
        &policy,
        &mut tool_ctx,
        request_body.as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::post_frame;
    use serde_json::{json, Value};

    #[test]
    fn mcp_http_handler_serves_initialize_tools_list_and_board_info_call() {
        let _guard = crate::platform::http_server::handlers::default_test_handler_context_guard();
        let ctx = crate::platform::http_server::handlers::build_default_test_handler_context();

        let init_raw = post_frame(
            &ctx,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}).to_string(),
        );
        let init_val: Value = serde_json::from_slice(&init_raw).expect("valid init json");
        assert_eq!(init_val["result"]["protocolVersion"], "2024-11-05");

        let list_raw = post_frame(
            &ctx,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}).to_string(),
        );
        let list_val: Value = serde_json::from_slice(&list_raw).expect("valid list json");
        let tools = list_val["result"]["tools"].as_array().expect("tools array");
        assert!(tools.iter().any(|t| t["name"] == "board_info"));

        let call_raw = post_frame(
            &ctx,
            &json!({
                "jsonrpc":"2.0",
                "id":3,
                "method":"tools/call",
                "params":{"name":"board_info","arguments":{}}
            })
            .to_string(),
        );
        let call_val: Value = serde_json::from_slice(&call_raw).expect("valid call json");
        assert_eq!(call_val["result"]["isError"], false);
        let text = call_val["result"]["content"][0]["text"]
            .as_str()
            .expect("board_info text");
        assert!(text.contains("firmware_version"));
    }
}
