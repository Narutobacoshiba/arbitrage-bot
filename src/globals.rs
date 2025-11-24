use once_cell::sync::Lazy;
use std::sync::Arc;

use crate::{
    BlockchainClient, config::networks::NETWORKS, config::env::{EnvConfig, load_config}
};

pub static ENV_CONFIG: Lazy<Arc<EnvConfig>> = Lazy::new(|| {
    let cfg = load_config().expect("Failed to load env");
    Arc::new(cfg)
});

pub static BLOCKCHAIN_CLIENT: Lazy<Arc<BlockchainClient>> = Lazy::new(|| {
    let mut client = BlockchainClient::new();

    for (env, networks) in NETWORKS.iter() {
        for (network, config) in networks.iter() {
            if let Some(rpc_url) = config.rpc {
                if let Err(e) = client.add_network(&network.to_string(), rpc_url) {
                    panic!(
                        "Failed to add network {:?} in environment {:?}: {}",
                        network, env, e
                    );
                }
            }
        }
    }

    Arc::new(client)
});
