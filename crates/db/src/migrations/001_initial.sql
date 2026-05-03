CREATE TABLE IF NOT EXISTS wallets (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    signer_type TEXT NOT NULL CHECK (signer_type IN ('hsm', 'software')),
    hsm_key_id  TEXT,
    is_master   INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS wallet_addresses (
    wallet_id        TEXT NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
    chain_id         TEXT NOT NULL,
    address          TEXT NOT NULL,
    derivation_path  TEXT,
    PRIMARY KEY (wallet_id, chain_id)
);

CREATE TABLE IF NOT EXISTS workflow_runs (
    id           TEXT PRIMARY KEY,
    config_json  TEXT NOT NULL,
    status       TEXT NOT NULL,
    created_at   INTEGER NOT NULL,
    completed_at INTEGER
);

CREATE TABLE IF NOT EXISTS workflow_steps (
    id              TEXT PRIMARY KEY,
    run_id          TEXT NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    type            TEXT NOT NULL,
    chain_id        TEXT,
    wallet_id       TEXT,
    status          TEXT NOT NULL DEFAULT 'pending',
    params_json     TEXT NOT NULL,
    result_json     TEXT,
    depends_on_json TEXT,
    sequence_order  INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_workflow_steps_run_id ON workflow_steps(run_id);

CREATE TABLE IF NOT EXISTS balance_cache (
    wallet_id     TEXT NOT NULL,
    chain_id      TEXT NOT NULL,
    token_address TEXT NOT NULL,
    amount        TEXT NOT NULL,
    usd_value     REAL,
    updated_at    INTEGER NOT NULL,
    PRIMARY KEY (wallet_id, chain_id, token_address)
);

CREATE TABLE IF NOT EXISTS price_cache (
    coingecko_id TEXT PRIMARY KEY,
    usd_price    REAL NOT NULL,
    updated_at   INTEGER NOT NULL
);
