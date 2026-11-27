//! Linux CLI command tree implemented with clap.

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "beetle")]
#[command(version, about = "Beetle AI Agent", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the unified Beetle runtime (control plane + agent) in the foreground
    Run {
        /// Optional config file path
        #[arg(short, long)]
        config: Option<String>,
    },

    /// Manage configuration values
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Show system status
    Status {
        /// Output JSON instead of plain text
        #[arg(long)]
        json: bool,
        /// Include the latest turn ledger for the specified chat_id
        #[arg(long)]
        chat_id: Option<String>,
    },

    /// Restart the Beetle service or process
    Restart,

    /// Stop the Beetle service
    Stop,

    /// Run diagnostic checks
    Doctor,

    /// Serve policy-governed Beetle hardware/system tools over MCP JSON-RPC 2.0 stdio
    McpServe,

    /// Inspect or control Linux release lifecycle
    Release {
        #[command(subcommand)]
        action: ReleaseAction,
    },

    /// Print version information
    Version,

    /// Internal programmable reasoning runner entry
    #[command(hide = true)]
    ReasoningRunner,
}

#[derive(Subcommand)]
pub enum ReleaseAction {
    /// Show Linux release / rollback status
    Status {
        /// Output JSON instead of plain text
        #[arg(long)]
        json: bool,
    },

    /// Roll back to the rollback release pointer
    Rollback,
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// Get a configuration value
    Get {
        /// Config key, for example `llm.provider`
        key: String,
    },

    /// Set a configuration value
    Set {
        /// Config key
        key: String,
        /// Config value
        value: String,
    },

    /// List all configuration values
    List,
}

#[cfg(test)]
mod tests {
    use super::{Cli, Commands};
    use clap::Parser;

    #[test]
    fn cli_accepts_run_subcommand() {
        let parsed = Cli::try_parse_from(["beetle", "run"]).expect("run should parse");
        assert!(matches!(parsed.command, Commands::Run { .. }));
        let mcp = Cli::try_parse_from(["beetle", "mcp-serve"]).expect("mcp-serve should parse");
        assert!(matches!(mcp.command, Commands::McpServe));
    }

    #[test]
    fn cli_rejects_removed_supervise_and_agent_subcommands() {
        assert!(
            Cli::try_parse_from(["beetle", "supervise"]).is_err(),
            "`supervise` has been merged into `run` and should no longer parse"
        );
        assert!(
            Cli::try_parse_from(["beetle", "agent"]).is_err(),
            "`agent` has been merged into `run` and should no longer parse"
        );
    }
}
