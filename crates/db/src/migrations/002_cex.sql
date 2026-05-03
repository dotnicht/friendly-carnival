CREATE TABLE IF NOT EXISTS cex_accounts (
    id         TEXT PRIMARY KEY,
    exchange   TEXT NOT NULL,
    label      TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
