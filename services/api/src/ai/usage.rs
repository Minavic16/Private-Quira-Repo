//! Token usage and configured cost estimation.
//!
//! Cost is only reported when a caller supplies pricing for the exact model
//! configuration. Quira does not hardcode provider prices in application logic,
//! and an unknown price is recorded as `null`, never guessed.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input_tokens: Option<u64>,
}

impl TokenUsage {
    pub fn new(input_tokens: u64, output_tokens: u64) -> Self {
        Self {
            input_tokens,
            output_tokens,
            cached_input_tokens: None,
        }
    }

    pub fn total_tokens(self) -> u64 {
        self.input_tokens.saturating_add(self.output_tokens)
    }

    pub fn add(&mut self, other: Self) {
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
        self.cached_input_tokens = match (self.cached_input_tokens, other.cached_input_tokens) {
            (None, None) => None,
            (left, right) => Some(left.unwrap_or(0).saturating_add(right.unwrap_or(0))),
        };
    }
}

/// Pricing as configured by an operator, with the source and date that make
/// the number auditable. It is not a claim that the price is current.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelPricing {
    pub input_per_million_usd: f64,
    pub output_per_million_usd: f64,
    pub currency: String,
    pub source: String,
    pub effective_date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl ModelPricing {
    pub fn validate(&self) -> Result<(), String> {
        if !self.input_per_million_usd.is_finite() || self.input_per_million_usd < 0.0 {
            return Err("input price must be finite and non-negative".to_owned());
        }
        if !self.output_per_million_usd.is_finite() || self.output_per_million_usd < 0.0 {
            return Err("output price must be finite and non-negative".to_owned());
        }
        if self.currency != "USD" {
            return Err("Phase 3 cost estimates support USD only".to_owned());
        }
        if self.source.trim().is_empty() {
            return Err("pricing source is required".to_owned());
        }
        if self.effective_date.trim().is_empty() {
            return Err("pricing effective_date is required".to_owned());
        }
        Ok(())
    }

    /// Estimated cost in USD. Cached input is charged at the ordinary input
    /// rate unless a provider-specific cached rate is added later; that
    /// conservatism is recorded in the run notes.
    pub fn estimate_usd(&self, usage: TokenUsage) -> Option<f64> {
        let input_price = self.input_per_million_usd / 1_000_000.0;
        let output_price = self.output_per_million_usd / 1_000_000.0;
        let cost =
            (usage.input_tokens as f64) * input_price + (usage.output_tokens as f64) * output_price;
        cost.is_finite().then_some(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pricing() -> ModelPricing {
        ModelPricing {
            input_per_million_usd: 2.0,
            output_per_million_usd: 10.0,
            currency: "USD".to_owned(),
            source: "test fixture".to_owned(),
            effective_date: "2026-10-30".to_owned(),
            notes: None,
        }
    }

    #[test]
    fn usage_totals_do_not_overflow() {
        let mut usage = TokenUsage::new(10, 20);
        usage.add(TokenUsage::new(1, 2));
        assert_eq!(usage.total_tokens(), 33);
    }

    #[test]
    fn cost_is_derived_from_configured_prices() {
        let cost = pricing()
            .estimate_usd(TokenUsage::new(1_000_000, 100_000))
            .expect("finite cost");
        assert!((cost - 3.0).abs() < 1e-9);
    }

    #[test]
    fn invalid_pricing_is_rejected() {
        let mut value = pricing();
        value.input_per_million_usd = -1.0;
        assert!(value.validate().is_err());

        value = pricing();
        value.currency = "NGN".to_owned();
        assert!(value.validate().is_err());
    }
}
