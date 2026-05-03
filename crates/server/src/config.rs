use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub grpc_addr: String,
    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            grpc_addr: env::var("GRPC_ADDR")
                .unwrap_or_else(|_| "0.0.0.0:50051".into()),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://crypto-panel.db".into()),
        }
    }
}
