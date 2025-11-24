use once_cell::sync::Lazy;
use std::{collections::HashMap, str::FromStr};

use crate::{config::enums::{Environment, Network}, globals::ENV_CONFIG};

#[derive(Debug, Clone)]
pub struct AddressList {
    pub uniswap_quoter_v2: Option<&'static str>,
    pub uniswap_quoter_v4: Option<&'static str>,
}

pub static ADDRESS_BOOK: Lazy<HashMap<Environment, HashMap<Network, AddressList>>> =
    Lazy::new(|| {
        use Environment::*;
        use Network::*;

        let mut book = HashMap::new();

        let mut prod = HashMap::new();
        prod.insert(
            Ethereum,
            AddressList {
                uniswap_quoter_v2: Some("0x61fFE014bA17989E743c5F6cB21bF9697530B21e"),
                uniswap_quoter_v4: Some("0x52f0e24d1c21c8a0cb1e5a5dd6198556bd9e1203"),
            },
        );
        prod.insert(
            Base,
            AddressList {
                uniswap_quoter_v2: Some("0x2626664c2603336E57B271c5C0b26F421741e481"),
                uniswap_quoter_v4: Some("0x0d5e0f971ed27fbff6c2837bf31316121532048d"),
            },
        );
        prod.insert(
            Story,
            AddressList {
                uniswap_quoter_v2: Some("0x1434Ae03CfA29d314da73fC18013CCd04f100af6"),
                uniswap_quoter_v4: Some("0x0000000000000000000000000000000000000000"),
            },
        );

        let mut local = HashMap::new();
        local.insert(
            Ethereum,
            AddressList {
                uniswap_quoter_v2: Some("0xEd1f6473345F45b75F8179591dd5bA1888cf2FB3"),
                uniswap_quoter_v4: Some("0x61b3f2011a92d183c7dbadbda940a7555ccf9227"),
            },
        );
        local.insert(
            Base,
            AddressList {
                uniswap_quoter_v2: Some("0xC5290058841028F1614F3A6F0F5816cAd0df5E27"),
                uniswap_quoter_v4: Some("0x4a6513c898fe1b2d0e78d3b0e0a4a151589b1cba"),
            },
        );
        local.insert(
            Story,
            AddressList {
                uniswap_quoter_v2: Some("0xf02b1a3386D1495BC6BDB3f98a48ad9dAa5ba232"),
                uniswap_quoter_v4: Some("0x0000000000000000000000000000000000000000"),
            },
        );

        book.insert(Production, prod);
        book.insert(Local, local);
        book
    });

pub fn get_address_list_by_name(network: &str) -> Result<&'static AddressList, String> {
    let env = ENV_CONFIG.environment;
    let network_enum = Network::from_str(network)?;
    ADDRESS_BOOK
        .get(&env)
        .ok_or_else(|| format!("No networks found for environment={:?}", env))?
        .get(&network_enum)
        .ok_or_else(|| {
            format!(
                "No address found for environment={:?}, network={:?}",
                env, network_enum
            )
        })
}

pub fn get_uniswap_quoter_v2(network: &str) -> Result<&'static str, String> {
    get_address_list_by_name(network)?
        .uniswap_quoter_v2
        .ok_or_else(|| format!("uniswap_quoter_v2 not found for network={}", network))
}

pub fn get_uniswap_quoter_v4(network: &str) -> Result<&'static str, String> {
    get_address_list_by_name(network)?
        .uniswap_quoter_v4
        .ok_or_else(|| format!("uniswap_quoter_v4 not found for network={}", network))
}