//! Forward-market assumptions exposed as a serializable Python value.

use pyo3::{pyclass, pymethods, types::PyAny, Bound, PyResult, Python};
use quantsupport::core::forwardmarket::configuration::{
    CurveRoll, FixingRoll, ForwardMarketConfiguration as NativeConfiguration, VolatilityRoll,
};

use crate::{
    common::{
        conversion::{extract_date, extract_day_counter, extract_market_index, from_py, qs_err},
        errors::invalid_value,
    },
    time::Date,
};

/// Assumptions for a deterministic future pricing context.
///
/// ``curve_roll`` accepts ``ImpliedForward`` or ``ConstantTenor``.
/// ``volatility_roll`` accepts ``ConstantTenor`` or ``ForwardVariance``.
/// Supply ``volatility_day_counter`` only for ``ForwardVariance``, which
/// requires it to measure elapsed variance and annualize the remaining variance.
/// ``fixing_roll`` accepts ``Project`` or ``Preserve``. Quotes and historical
/// fixings belong to the source market. The result has independent horizon risk.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct ForwardMarketConfiguration {
    inner: NativeConfiguration,
}

impl ForwardMarketConfiguration {
    pub const fn native(&self) -> &NativeConfiguration {
        &self.inner
    }
}

#[pymethods]
impl ForwardMarketConfiguration {
    #[new]
    #[pyo3(signature = (target_date, curve_roll = "ImpliedForward", volatility_roll = "ConstantTenor", fixing_roll = "Project", volatility_day_counter = None))]
    fn new(
        target_date: &Bound<'_, PyAny>,
        curve_roll: &str,
        volatility_roll: &str,
        fixing_roll: &str,
        volatility_day_counter: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let curve = match curve_roll.to_ascii_lowercase().as_str() {
            "impliedforward" => CurveRoll::ImpliedForward,
            "constanttenor" => CurveRoll::ConstantTenor,
            _ => {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "curve_roll must be ImpliedForward or ConstantTenor",
                ))
            }
        };
        let volatility = match (
            volatility_roll.to_ascii_lowercase().as_str(),
            volatility_day_counter,
        ) {
            ("constanttenor", None) => VolatilityRoll::ConstantTenor,
            ("constanttenor", Some(_)) => {
                return Err(invalid_value(
                    "ConstantTenor does not use volatility_day_counter",
                ))
            }
            ("forwardvariance", Some(counter)) => {
                VolatilityRoll::ForwardVariance(extract_day_counter(counter)?)
            }
            ("forwardvariance", None) => {
                return Err(invalid_value(
                    "ForwardVariance requires volatility_day_counter",
                ))
            }
            _ => {
                return Err(invalid_value(
                    "volatility_roll must be ConstantTenor or ForwardVariance",
                ))
            }
        };
        let fixings = match fixing_roll.to_ascii_lowercase().as_str() {
            "project" => FixingRoll::Project,
            "preserve" => FixingRoll::Preserve,
            _ => {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "fixing_roll must be Project or Preserve",
                ))
            }
        };
        Ok(Self {
            inner: NativeConfiguration::new(extract_date(target_date)?)
                .with_curve_roll(curve)
                .with_volatility(volatility)
                .with_fixings(fixings),
        })
    }

    /// Restores the complete native schema, including per-index overrides and export grids.
    #[staticmethod]
    fn from_dict(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: from_py(value, "forward market configuration")?,
        })
    }

    /// Returns the serializable native configuration.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(py, &self.inner).map_err(qs_err)
    }

    /// Horizon evaluation date.
    #[getter]
    fn target_date(&self) -> Date {
        Date::from(self.inner.target_date())
    }

    /// Returns a configuration with a different curve convention for one index.
    fn with_curve_override(&self, market_index: &Bound<'_, PyAny>, roll: &str) -> PyResult<Self> {
        let roll = match roll.to_ascii_lowercase().as_str() {
            "impliedforward" => CurveRoll::ImpliedForward,
            "constanttenor" => CurveRoll::ConstantTenor,
            _ => {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "Expected ImpliedForward or ConstantTenor",
                ))
            }
        };
        Ok(Self {
            inner: self
                .inner
                .clone()
                .with_curve_override(extract_market_index(market_index)?, roll),
        })
    }
}

impl_dict_protocol!(ForwardMarketConfiguration);
