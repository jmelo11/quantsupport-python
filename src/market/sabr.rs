//! Standalone SABR smile functions.
//!
//! These adapters convert Python arguments once and delegate to the core
//! `SabrParameters`/`SabrShape` implementation; SABR markets themselves are
//! configured through `VolatilitySurfaceConfiguration` and
//! `VolatilityCubeConfiguration`.

use pyo3::prelude::*;
use quantsupport::prelude::{SabrParameters, SabrShape, VolatilityType};

use crate::common::conversion::{extract_volatility_type, qs_err};

/// Return the Hagan (2002) SABR implied volatility at one strike.
///
/// Parameters
/// ----------
/// forward : float
///     Forward rate or price of the underlying.
/// strike : float
///     Absolute strike, in the same units as ``forward``.
/// expiry : float
///     Time to expiry in years.
/// alpha : float
///     Initial volatility level, strictly positive.
/// beta : float
///     CEV exponent in ``[0, 1]``.
/// rho : float
///     Forward-volatility correlation, strictly between -1 and 1.
/// nu : float
///     Volatility of volatility per square-root year, non-negative.
/// volatility_type : VolatilityType or str, optional
///     ``"Normal"`` (default) for a Bachelier volatility in forward units per
///     square-root year, or ``"Black"`` for a lognormal volatility.
/// shift : float, optional
///     Displacement added to forward and strike (shifted SABR). Defaults to 0.
///
/// Returns
/// -------
/// float
///     Implied volatility in the requested convention. With ``shift`` and
///     ``"Black"`` it is a shifted-lognormal volatility.
///
/// Raises
/// ------
/// QuantSupportValueError
///     For invalid parameters, or a non-positive shifted forward or strike
///     when the formula needs logarithms (Black, or Normal with ``beta > 0``).
#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature = (forward, strike, expiry, alpha, beta, rho, nu, volatility_type = None, shift = 0.0))]
fn sabr_volatility(
    forward: f64,
    strike: f64,
    expiry: f64,
    alpha: f64,
    beta: f64,
    rho: f64,
    nu: f64,
    volatility_type: Option<&Bound<'_, PyAny>>,
    shift: f64,
) -> PyResult<f64> {
    let volatility_type = volatility_type
        .map(extract_volatility_type)
        .transpose()?
        .unwrap_or(VolatilityType::Normal);
    SabrParameters::new(alpha, beta, rho, nu)
        .and_then(|parameters| parameters.with_shift(shift))
        .and_then(|parameters| {
            parameters.implied_volatility(forward, strike, expiry, &volatility_type)
        })
        .map_err(qs_err)
}

/// Return the SABR ``alpha`` that reproduces an at-the-money volatility.
///
/// Parameters
/// ----------
/// atm_volatility : float
///     Quoted ATM volatility in the convention of ``volatility_type``.
/// forward : float
///     Forward rate or price of the underlying.
/// expiry : float
///     Time to expiry in years.
/// beta : float
///     CEV exponent in ``[0, 1]``.
/// rho : float
///     Forward-volatility correlation, strictly between -1 and 1.
/// nu : float
///     Volatility of volatility per square-root year, non-negative.
/// volatility_type : VolatilityType or str, optional
///     ``"Normal"`` (default) or ``"Black"``.
/// shift : float, optional
///     Displacement added to the forward (shifted SABR). Defaults to 0.
///
/// Returns
/// -------
/// float
///     The smallest positive ``alpha`` whose Hagan ATM volatility equals
///     ``atm_volatility``.
///
/// Raises
/// ------
/// QuantSupportValueError
///     For invalid parameters or a forward outside the model domain.
/// QuantSupportError
///     When no positive ``alpha`` reproduces the ATM volatility.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature = (atm_volatility, forward, expiry, beta, rho, nu, volatility_type = None, shift = 0.0))]
fn sabr_alpha_from_atm(
    atm_volatility: f64,
    forward: f64,
    expiry: f64,
    beta: f64,
    rho: f64,
    nu: f64,
    volatility_type: Option<&Bound<'_, PyAny>>,
    shift: f64,
) -> PyResult<f64> {
    let volatility_type = volatility_type
        .map(extract_volatility_type)
        .transpose()?
        .unwrap_or(VolatilityType::Normal);
    SabrShape::new(beta, rho, nu)
        .and_then(|shape| shape.with_shift(shift))
        .and_then(|shape| shape.alpha_from_atm(atm_volatility, forward, expiry, &volatility_type))
        .map_err(qs_err)
}

/// Registers the SABR functions on the native module.
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(sabr_volatility, module)?)?;
    module.add_function(wrap_pyfunction!(sabr_alpha_from_atm, module)?)?;
    Ok(())
}
