use colored::Colorize;
use comfy_table::{presets::UTF8_FULL, Attribute, Cell, Color, ContentArrangement, Table};
use proto_gen::{
    balance::{Portfolio, WalletBalances},
    workflow::{WorkflowPlan, WorkflowStep},
};

pub fn print_portfolio(portfolio: &Portfolio) {
    println!("\n{}", "Portfolio".bold().underline());

    for wallet in &portfolio.wallets {
        print_wallet_balances(wallet);
    }

    println!(
        "\n{} {}",
        "Total:".bold(),
        format_usd(&portfolio.total_usd_value).green().bold()
    );
}

pub fn print_wallet_balances(wb: &WalletBalances) {
    println!(
        "\n  {} {} ({})",
        "▸".cyan(),
        wb.wallet_name.bold(),
        wb.wallet_id.dimmed()
    );

    if wb.balances.is_empty() {
        println!("    {}", "no balances found".dimmed());
        return;
    }

    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("Chain").add_attribute(Attribute::Bold),
            Cell::new("Token").add_attribute(Attribute::Bold),
            Cell::new("Amount").add_attribute(Attribute::Bold),
            Cell::new("USD Value").add_attribute(Attribute::Bold),
        ]);

    let mut sorted = wb.balances.clone();
    sorted.sort_by(|a, b| {
        b.usd_value
            .partial_cmp(&a.usd_value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for b in &sorted {
        let amount = format_token_amount(&b.raw_amount, b.token_decimals);
        let usd = if b.usd_value_available {
            format_usd(&format!("{:.2}", b.usd_value))
        } else {
            "—".into()
        };
        let chain_label = chain_label(&b.chain_id);
        table.add_row(vec![
            Cell::new(chain_label),
            Cell::new(&b.token_symbol).fg(Color::Cyan),
            Cell::new(amount),
            Cell::new(usd).fg(Color::Green),
        ]);
    }

    // Indent the table.
    for line in table.to_string().lines() {
        println!("    {line}");
    }

    println!(
        "    {} {}",
        "Wallet total:".dimmed(),
        format_usd(&wb.total_usd_value).green()
    );
}

pub fn print_workflow_plan(plan: &WorkflowPlan) {
    println!("\n{}", "Aggregation Plan".bold().underline());
    println!(
        "  Plan ID:        {}",
        plan.plan_id.dimmed()
    );
    println!("  Total steps:    {}", plan.total_step_count);
    println!(
        "  Estimated fees: {}",
        format_usd(&plan.estimated_total_fee_usd).yellow()
    );
    println!(
        "  Estimated out:  {}",
        format_usd(&plan.estimated_output_usd).green()
    );

    if plan.steps.is_empty() {
        println!("\n  {}", "No steps — nothing to aggregate.".dimmed());
        return;
    }

    println!("\n  {}", "Steps:".bold());
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("#").add_attribute(Attribute::Bold),
            Cell::new("Type").add_attribute(Attribute::Bold),
            Cell::new("Chain").add_attribute(Attribute::Bold),
            Cell::new("Description").add_attribute(Attribute::Bold),
            Cell::new("Deps").add_attribute(Attribute::Bold),
            Cell::new("Est. Fee").add_attribute(Attribute::Bold),
        ]);

    for (i, step) in plan.steps.iter().enumerate() {
        let step_type = step_type_label(step.r#type);
        let deps = if step.depends_on.is_empty() {
            "—".into()
        } else {
            step.depends_on
                .iter()
                .map(|d| &d[..8.min(d.len())])
                .collect::<Vec<_>>()
                .join(", ")
        };
        table.add_row(vec![
            Cell::new(i + 1),
            Cell::new(step_type).fg(step_type_color(step.r#type)),
            Cell::new(chain_label(&step.chain_id)),
            Cell::new(&step.description),
            Cell::new(deps).fg(Color::DarkGrey),
            Cell::new(if step.estimated_fee_usd.is_empty() {
                "—".into()
            } else {
                format_usd(&step.estimated_fee_usd)
            })
            .fg(Color::Yellow),
        ]);
    }

    for line in table.to_string().lines() {
        println!("  {line}");
    }
}

pub fn print_wallets(wallets: &[proto_gen::wallet::Wallet]) {
    if wallets.is_empty() {
        println!("{}", "No wallets configured.".dimmed());
        println!(
            "Add one with: {}",
            "cpanel wallet add --name <name> --signer hsm --key <key-label>".cyan()
        );
        return;
    }

    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("ID").add_attribute(Attribute::Bold),
            Cell::new("Name").add_attribute(Attribute::Bold),
            Cell::new("Signer").add_attribute(Attribute::Bold),
            Cell::new("Master").add_attribute(Attribute::Bold),
            Cell::new("Addresses").add_attribute(Attribute::Bold),
        ]);

    for w in wallets {
        let signer = match w.signer_type {
            1 => "HSM".yellow().to_string(),
            2 => "software".red().to_string(),
            _ => "?".normal().to_string(),
        };
        let master = if w.is_master {
            "✓ master".green().to_string()
        } else {
            String::new()
        };
        let addr_count = w.addresses.len().to_string();
        table.add_row(vec![
            Cell::new(&w.id[..8.min(w.id.len())]).fg(Color::DarkGrey),
            Cell::new(&w.name).add_attribute(Attribute::Bold),
            Cell::new(signer),
            Cell::new(master),
            Cell::new(addr_count),
        ]);
    }
    println!("{table}");
}

// ── helpers ─────────────────────────────────────────────────────────────────

fn format_usd(s: &str) -> String {
    format!("${s}")
}

fn format_token_amount(raw: &str, decimals: u32) -> String {
    let n: u128 = raw.parse().unwrap_or(0);
    let d = 10u128.pow(decimals);
    let whole = n / d;
    let frac = n % d;
    if decimals == 0 {
        return whole.to_string();
    }
    let frac_str = format!("{:0>width$}", frac, width = decimals as usize);
    let trimmed = frac_str.trim_end_matches('0');
    if trimmed.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{trimmed}")
    }
}

fn chain_label(chain_id: &str) -> String {
    match chain_id {
        "1"     => "Ethereum".into(),
        "42161" => "Arbitrum".into(),
        "10"    => "Optimism".into(),
        "8453"  => "Base".into(),
        "56"    => "BNB".into(),
        "137"   => "Polygon".into(),
        "43114" => "Avalanche".into(),
        "solana"       => "Solana".into(),
        "bitcoin"      => "Bitcoin".into(),
        "litecoin"     => "Litecoin".into(),
        "dogecoin"     => "Dogecoin".into(),
        "bitcoin-cash" => "BCH".into(),
        "ton"          => "TON".into(),
        other          => other.into(),
    }
}

fn step_type_label(t: i32) -> &'static str {
    match t {
        1 => "approve",
        2 => "swap",
        3 => "bridge",
        4 => "transfer",
        5 => "cex-withdraw",
        6 => "gas-fund",
        _ => "unknown",
    }
}

fn step_type_color(t: i32) -> Color {
    match t {
        1 => Color::DarkYellow,
        2 => Color::Cyan,
        3 => Color::Magenta,
        4 => Color::Blue,
        5 => Color::DarkGreen,
        6 => Color::Red,
        _ => Color::White,
    }
}
