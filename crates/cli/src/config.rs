use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Default config location: ~/.crypto-panel/config.toml
pub fn default_config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".crypto-panel")
        .join("config.toml")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_server_url")]
    pub server_url: String,

    #[serde(default)]
    pub aggregation: AggregationConfig,
}

fn default_server_url() -> String {
    "http://127.0.0.1:50051".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregationConfig {
    /// Wallet ID to consolidate funds into.
    pub master_wallet_id: Option<String>,

    /// Chain ID to consolidate funds on (e.g. "1" for Ethereum mainnet).
    pub target_chain_id: Option<String>,

    /// Token address to consolidate into. Defaults to native token.
    pub target_token: Option<String>,

    /// Skip balances below this USD value.
    #[serde(default = "default_dust_threshold")]
    pub dust_threshold_usd: f64,

    /// Max slippage in basis points (50 = 0.5%).
    #[serde(default = "default_slippage_bps")]
    pub max_slippage_bps: f64,

    /// Run in dry-run mode by default (no real transactions).
    #[serde(default = "default_dry_run")]
    pub dry_run: bool,

    /// Only sweep these chain IDs. Empty = all chains.
    #[serde(default)]
    pub include_chains: Vec<String>,

    /// Never sweep these wallet IDs.
    #[serde(default)]
    pub exclude_wallets: Vec<String>,

    /// Require manual confirmation before each signing step.
    #[serde(default)]
    pub confirm_each_step: bool,
}

fn default_dust_threshold() -> f64 { 1.0 }
fn default_slippage_bps() -> f64 { 50.0 }
fn default_dry_run() -> bool { true }

impl Default for AggregationConfig {
    fn default() -> Self {
        Self {
            master_wallet_id: None,
            target_chain_id: None,
            target_token: None,
            dust_threshold_usd: default_dust_threshold(),
            max_slippage_bps: default_slippage_bps(),
            dry_run: default_dry_run(),
            include_chains: vec![],
            exclude_wallets: vec![],
            confirm_each_step: false,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server_url: default_server_url(),
            aggregation: AggregationConfig::default(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config from {}", path.display()))?;
        toml::from_str(&text)
            .with_context(|| format!("parsing config at {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating config dir {}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).context("serializing config")?;
        std::fs::write(path, text)
            .with_context(|| format!("writing config to {}", path.display()))
    }

    /// Apply CLI overrides on top of the loaded config.
    pub fn apply_aggregation_overrides(&mut self, overrides: &AggregationOverrides) {
        let a = &mut self.aggregation;
        if let Some(v) = &overrides.master { a.master_wallet_id = Some(v.clone()); }
        if let Some(v) = &overrides.chain   { a.target_chain_id  = Some(v.clone()); }
        if let Some(v) = &overrides.token   { a.target_token     = Some(v.clone()); }
        if let Some(v) = overrides.dust     { a.dust_threshold_usd = v; }
        if let Some(v) = overrides.slippage { a.max_slippage_bps  = v; }
        if overrides.dry_run                { a.dry_run = true; }
        if overrides.live                   { a.dry_run = false; }
        if !overrides.chains.is_empty()     { a.include_chains = overrides.chains.clone(); }
    }
}

/// CLI flags that override config file values.
#[derive(Debug, Default)]
pub struct AggregationOverrides {
    pub master:   Option<String>,
    pub chain:    Option<String>,
    pub token:    Option<String>,
    pub dust:     Option<f64>,
    pub slippage: Option<f64>,
    pub dry_run:  bool,
    pub live:     bool,
    pub chains:   Vec<String>,
}
