use once_cell::sync::Lazy;
use std::{collections::HashMap, str::FromStr};

use crate::{config::enums::{Environment, Network}, globals::ENV_CONFIG};

#[derive(Debug, Clone)]
pub struct NETWORKS {
    pub rpc: Option<&'static str>,
    pub wss: Option<&'static str>,
    pub name: Option<&'static str>,
    pub native_symbol: Option<&'static str>,
}

pub static NETWORKS: Lazy<HashMap<Environment, HashMap<Network, NETWORKS>>> = Lazy::new(|| {
    use Environment::*;
    use Network::*;

    let mut book = HashMap::new();

    let mut prod = HashMap::new();
    prod.insert(
        Ethereum,
        NETWORKS {
            rpc: Some(""),
            wss: Some(""),
            name: Some("Ethereum"),
            native_symbol: Some("ETH"),
        },
    );
    prod.insert(
        Base,
        NETWORKS {
            rpc: Some(""),
            wss: Some(""),
            name: Some("Base"),
            native_symbol: Some("ETH"),
        },
    );
    prod.insert(
        Story,
        NETWORKS {
            rpc: Some(""),
            wss: Some(""),
            name: Some("Story"),
            native_symbol: Some("IP"),
        },
    );

    let mut local = HashMap::new();
    local.insert(
        Ethereum,
        NETWORKS {
            rpc: Some(""),
            wss: Some(""),
            name: Some("Ethereum Sepolia"),
            native_symbol: Some("ETH"),
        },
    );
    local.insert(
        Base,
        NETWORKS {
            rpc: Some(""),
            wss: Some(""),
            name: Some("Base Sepolia"),
            native_symbol: Some("ETH"),
        },
    );
    local.insert(
        Story,
        NETWORKS {
            rpc: Some(""),
            wss: Some(""),
            name: Some("Story Aeneid"),
            native_symbol: Some("IP"),
        },
    );

    book.insert(Production, prod);
    book.insert(Local, local);
    book
});

pub fn get_networks_by_name(network: &str) -> Result<&'static NETWORKS, String> {
    let env = ENV_CONFIG.environment;
    let network_enum = Network::from_str(network)?;
    NETWORKS
        .get(&env)
        .ok_or_else(|| format!("No networks found for environment={:?}", env))?
        .get(&network_enum)
        .ok_or_else(|| {
            format!(
                "No config found for environment={:?}, network={:?}",
                env, network_enum
            )
        })
}

pub fn get_rpc(network: &str) -> Result<&'static str, String> {
    get_networks_by_name(network)?
        .rpc
        .ok_or_else(|| format!("rpc not found for network={}", network))
}

pub fn get_wss(network: &str) -> Result<&'static str, String> {
    get_networks_by_name(network)?
        .wss
        .ok_or_else(|| format!("wss not found for network={}", network))
}

pub fn get_network_name(network: &str) -> Result<&'static str, String> {
    get_networks_by_name(network)?
        .name
        .ok_or_else(|| format!("network name not found for network={}", network))
}

pub fn get_native_symbol(network: &str) -> Result<&'static str, String> {
    get_networks_by_name(network)?
        .native_symbol
        .ok_or_else(|| format!("native symbol not found for network={}", network))
}
