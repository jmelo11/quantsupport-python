//! Financial periods and conversion to frequency.

use crate::common::{
    conversion::extract_time_unit,
    enums::{Frequency, TimeUnit},
};
use pyo3::{pyclass, pymethods, Bound, PyAny, PyResult};
use quantsupport::prelude::Period as QsPeriod;

/// A financial period such as `5Y`, `6M` or `1Y6M`.
///
/// Wherever the bindings expect a period, a [`Period`] or its string form
/// may be passed.
#[pyclass(module = "quantsupport", name = "Period", eq, frozen, from_py_object)]
#[derive(Clone, PartialEq, Eq)]
pub struct Period {
    inner: QsPeriod,
}

impl From<QsPeriod> for Period {
    fn from(inner: QsPeriod) -> Self {
        Self { inner }
    }
}

impl From<Period> for QsPeriod {
    fn from(value: Period) -> Self {
        value.inner
    }
}

#[pymethods]
impl Period {
    #[new]
    fn new(length: i32, units: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: QsPeriod::new(length, extract_time_unit(units)?),
        })
    }

    /// Parses a period string such as `"5Y"`, `"6M"` or `"1Y6M"`.
    #[staticmethod]
    fn parse(s: &str) -> PyResult<Self> {
        crate::common::conversion::parse_str_enum::<QsPeriod>(s, "period")
            .map(|inner| Self { inner })
    }

    /// Builds the period equivalent to a [`Frequency`].
    #[staticmethod]
    fn from_frequency(freq: Frequency) -> PyResult<Self> {
        QsPeriod::from_frequency(freq.into())
            .map(|inner| Self { inner })
            .ok_or_else(|| {
                crate::common::errors::invalid_value(
                    "frequency has no period equivalent".to_string(),
                )
            })
    }

    #[getter]
    fn length(&self) -> i32 {
        self.inner.length()
    }

    #[getter]
    fn units(&self) -> TimeUnit {
        self.inner.units().into()
    }

    /// The [`Frequency`] equivalent of this period.
    fn frequency(&self) -> Frequency {
        self.inner.frequency().into()
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __repr__(&self) -> String {
        format!("Period('{}')", self.inner)
    }
}
