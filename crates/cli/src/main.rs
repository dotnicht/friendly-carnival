mod client;
mod config;
mod output;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use colored::Colorize;
use config::{AggregationOverrides, Config};
use proto_gen::workflow::AggregationConfig as ProtoAggConfig;
use std::path::PathBuf;

/// crypto-panel CLI — manage your multi-chain wallet.
#[derive(Parser)]
#[command(name = "cpanel", version, about, long_about = None)]
struct Cli {
    /// Path to config file [default: ~/.crypto-panel/config.toml]
    #[arg(long, global = true, env = "CPANEL_CONFIG")]
    config: Option<PathBuf>,

    /// gRPC server URL [default: from config or http://127.0.0.1:50051]
    #[arg(long, global = true, env = "CPANEL_SERVER")]
    server: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show portfolio balances across all wallets and chains.
    Portfolio {
        /// Filter to specific wallet IDs (comma-separated).
        #[arg(long)]
        wallets: Option<String>,
    },

    /// Wallet management.
    #[command(subcommand)]
    Wallet(WalletCommands),

    /// Plan an aggregation workflow (consolidate all funds to master wallet).
    Aggregate {
        /// Master wallet ID to consolidate into. Overrides config.
        #[arg(long)]
        master: Option<String>,

        /// Target chain ID (e.g. "1" for Ethereum). Overrides config.
        #[arg(long)]
        chain: Option<String>,

        /// Target token address (leave blank for native token). Overrides config.
        #[arg(long)]
        token: Option<String>,

        /// Skip balances below this USD value [default: from config].
        #[arg(long)]
        dust: Option<f64>,

        /// Max slippage in basis points [default: from config].
        #[arg(long)]
        slippage: Option<f64>,

        /// Force dry-run mode (no real transactions).
        #[arg(long, conflicts_with = "live")]
        dry_run: bool,

        /// Execute for real (overrides config dry_run = true).
        #[arg(long, conflicts_with = "dry_run")]
        live: bool,

        /// Only sweep these chains (comma-separated chain IDs, e.g. "1,42161,10").
        #[arg(long, value_delimiter = ',')]
        chains: Vec<String>,

        /// Just show the plan, don't start execution.
        #[arg(long, default_value = "true")]
        plan_only: bool,
    },

    /// Show or edit the config file.
    Config {
        #[command(subcommand)]
        action: ConfigCommands,
    },
}

#[derive(Subcommand)]
enum WalletCommands {
    /// List all configured wallets.
    List,

    /// Add a new wallet.
    Add {
        #[arg(long)]
        name: String,

        /// Signer type: "hsm" or "software".
        #[arg(long, default_value = "hsm")]
        signer: String,

        /// HSM key label (required for signer = hsm).
        #[arg(long)]
        key: Option<String>,
    },

    /// Mark a wallet as the master (aggregation target).
    SetMaster {
        /// Wallet ID.
        id: String,
    },

    /// Add an address for a wallet on a specific chain.
    AddAddress {
        /// Wallet ID.
        #[arg(long)]
        wallet: String,

        /// Chain ID (e.g. "1", "solana", "bitcoin").
        #[arg(long)]
        chain: String,

        /// Address string.
        #[arg(long)]
        address: String,

        /// BIP-44 derivation path (optional).
        #[arg(long)]
        path: Option<String>,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Print the current config.
    Show,

    /// Print the path to the config file.
    Path,

    /// Write a default config file (does not overwrite if it exists).
    Init,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("warn".parse()?),
        )
        .without_time()
        .init();

    let cli = Cli::parse();

    let config_path = cli.config.unwrap_or_else(config::default_config_path);
    let mut cfg = Config::load(&config_path)?;

    if let Some(s) = cli.server {
        cfg.server_url = s;
    }

    match cli.command {
        Commands::Config { action } => handle_config(action, &cfg, &config_path),

        Commands::Portfolio { wallets } => {
            let mut clients = connect(&cfg.server_url).await?;
            let wallet_ids = wallets
                .map(|s| s.split(',').map(|s| s.trim().to_owned()).collect())
                .unwrap_or_default();
            let portfolio = clients.get_portfolio(wallet_ids).await?;
            output::print_portfolio(&portfolio);
            Ok(())
        }

        Commands::Wallet(cmd) => handle_wallet(cmd, &cfg).await,

        Commands::Aggregate {
            master,
            chain,
            token,
            dust,
            slippage,
            dry_run,
            live,
            chains,
            plan_only,
        } => {
            let overrides = AggregationOverrides {
                master,
                chain,
                token,
                dust,
                slippage,
                dry_run,
                live,
                chains,
            };
            cfg.apply_aggregation_overrides(&overrides);

            let a = &cfg.aggregation;

            let master_wallet_id = a.master_wallet_id.clone().unwrap_or_else(|| {
                // Try to find it from the server below; for now bail with a helpful message.
                String::new()
            });

            if master_wallet_id.is_empty() {
                bail!(
                    "no master wallet configured.\n\
                     Set it in {} under [aggregation] master_wallet_id,\n\
                     or pass --master <wallet-id>.\n\
                     Use `cpanel wallet list` to see wallet IDs.",
                    config_path.display()
                );
            }

            let target_chain_id = a.target_chain_id.clone().unwrap_or_else(|| "1".into());
            let target_token = a
                .target_token
                .clone()
                .unwrap_or_else(|| "0x0000000000000000000000000000000000000000".into());

            let proto_cfg = ProtoAggConfig {
                master_wallet_id: master_wallet_id.clone(),
                source_wallet_ids: vec![],
                source_chain_ids: a.include_chains.clone(),
                target_token_address: target_token,
                target_chain_id,
                dust_threshold_usd: a.dust_threshold_usd,
                max_slippage_bps: a.max_slippage_bps,
                dry_run: a.dry_run,
                require_confirmation_per_step: a.confirm_each_step,
            };

            let mode = if a.dry_run {
                "dry-run".yellow().to_string()
            } else {
                "LIVE".red().bold().to_string()
            };
            println!(
                "\n{} Planning aggregation ({mode}) → master wallet {}",
                "▸".cyan(),
                &master_wallet_id[..8.min(master_wallet_id.len())].dimmed()
            );

            let mut clients = connect(&cfg.server_url).await?;
            let plan = clients.plan_aggregation(proto_cfg).await?;
            output::print_workflow_plan(&plan);

            if plan_only {
                println!(
                    "\n{} Pass {} to execute.\n",
                    "ℹ".blue(),
                    "--plan-only false".cyan()
                );
            }

            Ok(())
        }
    }
}

async fn handle_wallet(cmd: WalletCommands, cfg: &Config) -> Result<()> {
    let mut clients = connect(&cfg.server_url).await?;

    match cmd {
        WalletCommands::List => {
            let wallets = clients.list_wallets().await?;
            output::print_wallets(&wallets);
        }

        WalletCommands::Add { name, signer, key } => {
            use proto_gen::wallet::AddWalletRequest;
            let signer_type = match signer.as_str() {
                "hsm"      => 1i32,
                "software" => 2i32,
                other => bail!("unknown signer type '{other}' — use 'hsm' or 'software'"),
            };
            if signer_type == 1 && key.is_none() {
                bail!("--key <key-label> is required for HSM signers");
            }
            let resp = clients
                .wallet
                .add_wallet(AddWalletRequest {
                    name: name.clone(),
                    signer_type,
                    hsm_key_id: key.unwrap_or_default(),
                })
                .await
                .context("AddWallet")?
                .into_inner();

            if let Some(w) = resp.wallet {
                println!("{} Added wallet '{}' ({})", "✓".green(), name, w.id.dimmed());
            }
        }

        WalletCommands::SetMaster { id } => {
            use proto_gen::wallet::SetMasterWalletRequest;
            clients
                .wallet
                .set_master_wallet(SetMasterWalletRequest { id: id.clone() })
                .await
                .context("SetMasterWallet")?;
            println!("{} Wallet {} is now the master.", "✓".green(), id.dimmed());
        }

        WalletCommands::AddAddress { wallet, chain, address, path } => {
            use proto_gen::wallet::AddAddressRequest;
            clients
                .wallet
                .add_address(AddAddressRequest {
                    wallet_id: wallet.clone(),
                    chain_id: chain.clone(),
                    address: address.clone(),
                    derivation_path: path.unwrap_or_default(),
                })
                .await
                .context("AddAddress")?;
            println!(
                "{} Added {} address {} to wallet {}",
                "✓".green(),
                chain.cyan(),
                address.dimmed(),
                &wallet[..8.min(wallet.len())].dimmed()
            );
        }
    }
    Ok(())
}

fn handle_config(action: ConfigCommands, cfg: &Config, path: &PathBuf) -> Result<()> {
    match action {
        ConfigCommands::Path => {
            println!("{}", path.display());
        }
        ConfigCommands::Show => {
            let text = toml::to_string_pretty(cfg).context("serializing config")?;
            println!("{text}");
        }
        ConfigCommands::Init => {
            if path.exists() {
                println!(
                    "{} Config already exists at {}",
                    "ℹ".blue(),
                    path.display()
                );
            } else {
                cfg.save(path)?;
                println!(
                    "{} Created default config at {}\n  Edit it with your master_wallet_id and settings.",
                    "✓".green(),
                    path.display()
                );
            }
        }
    }
    Ok(())
}

async fn connect(server_url: &str) -> Result<client::Clients> {
    client::Clients::connect(server_url).await
}
