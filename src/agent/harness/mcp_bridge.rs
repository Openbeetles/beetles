//! Governed `MCP-Lite` hardware peripheral bridge for Beetle OS (`BeetleMcpNode` & `McpPeerBridge`).
//! 基于上游 `edge_harness::mcp_lite` 的甲壳虫治理级双向硬件外设协议桥接层（零平台直引）。

use crate::agent::harness::mapping::build_harness_tool_specs;
use crate::error::{Error, Result};
use crate::tools::{ToolContext, ToolExecutionGateDecision, ToolPolicyContext, ToolRegistry};
use edge_harness::{
    ActionCall, ActionDispatcher, ActuationOutcome, McpDeviceServer, McpRemoteClient, McpTransport,
    ToolFault, ToolSpec as HarnessToolSpec,
};
use std::sync::Mutex;

struct GovernedRegistryDispatcher<'a, 'p> {
    registry: &'a ToolRegistry,
    policy: &'a ToolPolicyContext<'p>,
    ctx: &'a mut dyn ToolContext,
    specs: Vec<HarnessToolSpec>,
}

impl ActionDispatcher for GovernedRegistryDispatcher<'_, '_> {
    fn specs(&self) -> &[HarnessToolSpec] {
        &self.specs
    }

    fn actuate(&mut self, call: &ActionCall) -> ActuationOutcome {
        if !self.registry.is_llm_tool_visible(&call.name, self.policy) {
            return ActuationOutcome::from_fault(
                &call.name,
                ToolFault::PolicyDenied {
                    reason: format!("tool '{}' is not exposed on this MCP surface", call.name),
                },
            );
        }
        let normalized = self
            .registry
            .normalize_llm_tool_args(&call.name, &call.arguments);
        let permit =
            match self
                .registry
                .assess_llm_execution(&call.name, normalized.as_ref(), self.policy)
            {
                Ok(ToolExecutionGateDecision::Allow(p)) => p,
                Ok(ToolExecutionGateDecision::Deny { reason }) => {
                    return ActuationOutcome::from_fault(
                        &call.name,
                        ToolFault::PolicyDenied { reason },
                    );
                }
                Err(err) if err.stage() == "tool_protocol_contract" => {
                    return ActuationOutcome::from_fault(
                        &call.name,
                        ToolFault::ProtocolViolation {
                            hint: err.to_string(),
                        },
                    );
                }
                Err(err) => {
                    return ActuationOutcome::from_fault(
                        &call.name,
                        ToolFault::Permanent {
                            reason: err.to_string(),
                        },
                    );
                }
            };

        if let crate::orchestrator::ToolDecision::Deny { reason } =
            crate::orchestrator::can_execute_tool_for_channel_pub(
                &call.name,
                permit.requires_network(),
                self.policy.channel,
            )
        {
            return ActuationOutcome::from_fault(
                &call.name,
                ToolFault::PolicyDenied {
                    reason: reason.to_string(),
                },
            );
        }

        match self
            .registry
            .execute_permitted(&permit, normalized.as_ref(), self.ctx)
        {
            Ok(out) if out.failure_kind.is_none() && out.blocker.is_none() => {
                let clean = crate::util::scrub_credentials(&out.content);
                if permit.shape().effect_class.is_mutating() {
                    ActuationOutcome::verified_effect(clean)
                } else {
                    ActuationOutcome::verified_read(clean)
                }
            }
            Ok(out) => ActuationOutcome::from_fault(
                &call.name,
                ToolFault::Permanent {
                    reason: crate::util::scrub_credentials(&out.content),
                },
            ),
            Err(err) => ActuationOutcome::from_fault(
                &call.name,
                ToolFault::Permanent {
                    reason: crate::util::scrub_credentials(&err.to_string()),
                },
            ),
        }
    }
}

/// Lazy `ToolContext` backed by `crate::Platform` that only opens an outbound HTTP client
/// if an invoked MCP tool actually performs network IO (zero TLS allocation on local hardware tools).
pub struct LazyPlatformToolContext<'a> {
    platform: &'a dyn crate::Platform,
    config: &'a crate::config::AppConfig,
    http: Option<Box<dyn crate::platform::PlatformHttpClient>>,
    locale: crate::i18n::Locale,
}

impl<'a> LazyPlatformToolContext<'a> {
    /// Construct a lazy platform-backed `ToolContext` with the resolved device `locale`.
    pub fn new(
        platform: &'a dyn crate::Platform,
        config: &'a crate::config::AppConfig,
        locale: crate::i18n::Locale,
    ) -> Self {
        Self {
            platform,
            config,
            http: None,
            locale,
        }
    }

    fn ensure_http(&mut self) -> Result<&mut (dyn crate::platform::PlatformHttpClient + 'static)> {
        if self.http.is_none() {
            self.http = Some(crate::network::create_http_client_with_config(
                self.platform,
                self.config,
                crate::network::HttpClientClass::Background,
            )?);
        }
        self.http
            .as_deref_mut()
            .ok_or_else(|| Error::config("mcp_http", "http client unavailable"))
    }
}

impl ToolContext for LazyPlatformToolContext<'_> {
    fn get_with_headers(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<(u16, crate::platform::ResponseBody)> {
        self.ensure_http()?.get(url, headers)
    }

    fn post_with_headers(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<(u16, crate::platform::ResponseBody)> {
        self.ensure_http()?.post(url, headers, body)
    }

    fn user_locale(&self) -> crate::i18n::Locale {
        self.locale
    }
}

/// Exposes policy-authorized Beetle tools as a standard JSON-RPC 2.0 MCP peripheral node.
pub struct BeetleMcpNode;

impl BeetleMcpNode {
    /// Handle one raw MCP JSON-RPC 2.0 frame (`initialize`, `tools/list`, `tools/call`)
    /// under Beetle's full `ToolPolicyContext` + `orchestrator` resource admission + credential scrubbing.
    pub fn handle_governed_frame(
        node_name: &str,
        registry: &ToolRegistry,
        policy: &ToolPolicyContext<'_>,
        ctx: &mut dyn ToolContext,
        request_json: &[u8],
    ) -> Vec<u8> {
        let llm_specs = registry.tool_specs_for_llm(policy);
        let specs = build_harness_tool_specs(registry, &llm_specs);
        let dispatcher = GovernedRegistryDispatcher {
            registry,
            policy,
            ctx,
            specs,
        };
        let mut server = McpDeviceServer::new(node_name, dispatcher);
        server.handle_frame(request_json)
    }
}

/// Thread-safe bridge mounting a remote `MCP-Lite` hardware peripheral node into Beetle OS.
pub struct McpPeerBridge<T> {
    client: Mutex<McpRemoteClient<T>>,
}

impl<T: McpTransport> McpPeerBridge<T> {
    /// Wrap a byte-frame `McpTransport` (UART, BLE, HTTP, Matrix relay) and discover remote tools.
    pub fn connect_and_discover(transport: T) -> Result<(Self, Vec<HarnessToolSpec>)> {
        let mut client = McpRemoteClient::new(transport);
        client
            .discover_tools()
            .map_err(|f| Error::config("mcp_discover", format!("{f:?}")))?;
        let specs = client.specs().to_vec();
        Ok((
            Self {
                client: Mutex::new(client),
            },
            specs,
        ))
    }

    /// Invoke a discovered remote peripheral tool and return scrubbed UTF-8 observation text.
    pub fn call_remote_tool(&self, call_id: &str, name: &str, args_json: &str) -> Result<String> {
        let mut guard = self
            .client
            .lock()
            .map_err(|_| Error::config("mcp_call", "mcp peer mutex poisoned"))?;
        let outcome = guard.actuate(&ActionCall {
            id: call_id.to_string(),
            name: name.to_string(),
            arguments: args_json.to_string(),
        });
        match outcome.fault {
            None => Ok(crate::util::scrub_credentials(&outcome.observation)),
            Some(fault) => Err(Error::config("mcp_call", format!("{fault:?}"))),
        }
    }
}
