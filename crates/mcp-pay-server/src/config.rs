use std::env;
use std::net::SocketAddr;

/// Server configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    /// HTTP server bind address
    pub http_addr: SocketAddr,

    /// Service identifier
    pub service_name: String,

    /// Payment recipient address (for x402)
    pub pay_to_address: String,

    /// x402 facilitator URL
    pub x402_facilitator: String,

    /// Network identifier (CAIP-2)
    pub network: String,

    /// Asset for payment
    pub asset: String,

    /// Token contract address
    pub contract: Option<String>,

    /// Price per paid call in USD
    pub price_per_call: String,

    /// Enable debug mode
    #[allow(dead_code, reason = "unused by the current server entry point")]
    pub debug: bool,
}

/// The zero address. Payments sent to it cannot be recovered.
const ZERO_ADDRESS: &str = "0x0000000000000000000000000000000000000000";

impl Config {
    /// Load configuration from environment variables.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Load configuration through `lookup`, which returns the value of a variable.
    ///
    /// `PAY_TO_ADDRESS` is required and must be a `0x` address with 40 hex
    /// characters. The zero address is refused unless `ALLOW_ZERO_PAY_TO` is
    /// set to `1` or `true`, for local demos. `PRICE_PER_CALL` must be a
    /// positive decimal such as `0.003`.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let pay_to_address = lookup("PAY_TO_ADDRESS").ok_or_else(|| {
            anyhow::anyhow!(
                "PAY_TO_ADDRESS is not set: set it to the 0x address that receives payments"
            )
        })?;
        if !is_evm_address(&pay_to_address) {
            anyhow::bail!(
                "PAY_TO_ADDRESS={pay_to_address} is not an address: expected 0x followed by 40 hex characters"
            );
        }
        if pay_to_address.eq_ignore_ascii_case(ZERO_ADDRESS)
            && !lookup("ALLOW_ZERO_PAY_TO").is_some_and(|v| is_truthy(&v))
        {
            anyhow::bail!(
                "PAY_TO_ADDRESS is the zero address, so payments sent to it are lost; \
                 set a real recipient, or ALLOW_ZERO_PAY_TO=1 for a local demo"
            );
        }

        let price_per_call = lookup("PRICE_PER_CALL").unwrap_or_else(|| "0.003".to_string());
        if !is_positive_decimal(&price_per_call) {
            anyhow::bail!(
                "PRICE_PER_CALL={price_per_call} is not a positive decimal such as 0.003"
            );
        }

        Ok(Self {
            http_addr: lookup("HTTP_ADDR")
                .unwrap_or_else(|| "127.0.0.1:3000".to_string())
                .parse()?,

            service_name: lookup("SERVICE_NAME").unwrap_or_else(|| "mcp-pay-weather".to_string()),

            pay_to_address,

            x402_facilitator: lookup("X402_FACILITATOR")
                .unwrap_or_else(|| "https://x402.org/facilitator".to_string()),

            network: lookup("NETWORK").unwrap_or_else(|| "eip155:8453".to_string()),

            asset: lookup("ASSET").unwrap_or_else(|| "USDC".to_string()),

            contract: lookup("CONTRACT"),

            price_per_call,

            debug: lookup("DEBUG").is_some_and(|v| is_truthy(&v)),
        })
    }

    /// Create a test configuration.
    #[cfg(test)]
    pub fn test_config() -> Self {
        Self {
            http_addr: "127.0.0.1:3000".parse().unwrap(),
            service_name: "test-weather".to_string(),
            pay_to_address: "0x1234567890abcdef1234567890abcdef12345678".to_string(),
            x402_facilitator: "https://test.x402.org/facilitator".to_string(),
            network: "eip155:84532".to_string(), // Base Sepolia
            asset: "USDC".to_string(),
            contract: Some("0x036CbD53842c5426634e7929541eC2318f3dCF7e".to_string()),
            price_per_call: "0.001".to_string(),
            debug: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env().expect("Failed to load config from environment")
    }
}

/// Whether `value` is `0x` followed by 40 hex characters.
fn is_evm_address(value: &str) -> bool {
    value
        .strip_prefix("0x")
        .is_some_and(|hex| hex.len() == 40 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Whether `value` is a decimal above zero, such as `3`, `0.003` or `1.50`.
fn is_positive_decimal(value: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let well_formed = match value.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(value),
    };
    well_formed && value.bytes().any(|b| (b'1'..=b'9').contains(&b))
}

fn is_truthy(value: &str) -> bool {
    value == "1" || value.eq_ignore_ascii_case("true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = Config::test_config();
        assert_eq!(config.service_name, "test-weather");
        assert_eq!(config.asset, "USDC");
    }

    const ADDRESS: &str = "0x1234567890abcdef1234567890abcdef12345678";

    fn load(vars: &[(&str, &str)]) -> anyhow::Result<Config> {
        Config::from_lookup(|key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn test_valid_config_loads() {
        let config = load(&[("PAY_TO_ADDRESS", ADDRESS)]).unwrap();
        assert_eq!(config.pay_to_address, ADDRESS);
        assert_eq!(config.price_per_call, "0.003");

        for price in ["0.003", "1", "1.50", "10"] {
            let config = load(&[("PAY_TO_ADDRESS", ADDRESS), ("PRICE_PER_CALL", price)]).unwrap();
            assert_eq!(config.price_per_call, price);
        }
    }

    #[test]
    fn test_missing_pay_to_address_is_refused() {
        let err = load(&[]).unwrap_err().to_string();
        assert!(err.contains("PAY_TO_ADDRESS is not set"), "{err}");
    }

    #[test]
    fn test_malformed_pay_to_address_is_refused() {
        for address in [
            "",
            "0x",
            "1234567890abcdef1234567890abcdef12345678",
            "0x1234567890abcdef1234567890abcdef1234567",
            "0x1234567890abcdef1234567890abcdef123456789",
            "0x1234567890abcdef1234567890abcdef1234567g",
            "alice.eth",
        ] {
            let err = load(&[("PAY_TO_ADDRESS", address)])
                .unwrap_err()
                .to_string();
            assert!(err.contains("is not an address"), "{address}: {err}");
        }
    }

    #[test]
    fn test_zero_address_needs_opt_in() {
        let err = load(&[("PAY_TO_ADDRESS", ZERO_ADDRESS)])
            .unwrap_err()
            .to_string();
        assert!(err.contains("zero address"), "{err}");

        let err = load(&[("PAY_TO_ADDRESS", ZERO_ADDRESS), ("ALLOW_ZERO_PAY_TO", "0")])
            .unwrap_err()
            .to_string();
        assert!(err.contains("zero address"), "{err}");

        for opt_in in ["1", "true", "TRUE"] {
            let config = load(&[
                ("PAY_TO_ADDRESS", ZERO_ADDRESS),
                ("ALLOW_ZERO_PAY_TO", opt_in),
            ])
            .unwrap();
            assert_eq!(config.pay_to_address, ZERO_ADDRESS);
        }
    }

    #[test]
    fn test_invalid_price_is_refused() {
        for price in [
            "", "abc", "-1", "0", "0.000", "1.", ".5", "1e3", "1.2.3", " 1", "NaN",
        ] {
            let err = load(&[("PAY_TO_ADDRESS", ADDRESS), ("PRICE_PER_CALL", price)])
                .unwrap_err()
                .to_string();
            assert!(err.contains("PRICE_PER_CALL"), "{price:?}: {err}");
        }
    }
}
