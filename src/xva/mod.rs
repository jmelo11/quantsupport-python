//! XVA configuration and results.
//!
//! - [`XvaConfig`] wraps `XVAEngineConfig` for the simulation and its models.
//! - [`CsaTerms`] holds the client's collateral, credit and funding terms.
//! - [`NettingSet`] groups trades under one client with its CSA terms.
//! - [`XvaResult`] exposes per-netting-set XVA values and sensitivities as
//!   pandas DataFrames.

mod nettingset;
mod results;

pub use nettingset::{CsaTerms, NettingSet, XvaConfig};
pub use results::{ExposureProfile, XvaResult};
