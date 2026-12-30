//! Calendar dates and date arithmetic.

use crate::common::conversion::{extract_period, extract_time_unit, qs_err};
use pyo3::{
    pyclass, pymethods,
    types::{PyAnyMethods, PyDate},
    Bound, IntoPyObjectExt, Py, PyAny, PyResult, Python,
};
use quantsupport::prelude::Date as QsDate;

/// A calendar date.
///
/// Wherever the bindings expect a date, a [`Date`], an ISO string
/// (`"2025-11-11"`) or a `datetime.date` may be passed.
#[pyclass(
    module = "quantsupport",
    name = "Date",
    eq,
    ord,
    frozen,
    hash,
    from_py_object
)]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    inner: QsDate,
}

impl From<QsDate> for Date {
    fn from(inner: QsDate) -> Self {
        Self { inner }
    }
}

impl From<Date> for QsDate {
    fn from(value: Date) -> Self {
        value.inner
    }
}

#[pymethods]
impl Date {
    #[new]
    fn new(year: i32, month: u32, day: u32) -> PyResult<Self> {
        // Goes through the string parser to avoid the library's panic on
        // invalid dates.
        let inner = QsDate::from_str(&format!("{year:04}-{month:02}-{day:02}"), "%Y-%m-%d")
            .map_err(|_| {
                crate::common::errors::invalid_value(format!("invalid date: {year}-{month}-{day}"))
            })?;
        Ok(Self { inner })
    }

    /// Parses a date string; `fmt` follows chrono's `strftime` syntax.
    #[staticmethod]
    #[pyo3(signature = (s, fmt = "%Y-%m-%d"))]
    fn parse(s: &str, fmt: &str) -> PyResult<Self> {
        Ok(Self {
            inner: QsDate::from_str(s, fmt).map_err(qs_err)?,
        })
    }

    #[getter]
    fn year(&self) -> i32 {
        self.inner.year()
    }

    #[getter]
    fn month(&self) -> u32 {
        self.inner.month()
    }

    #[getter]
    fn day(&self) -> u32 {
        self.inner.day()
    }

    /// Day of the week (e.g. `"Monday"`).
    fn weekday(&self) -> String {
        format!("{:?}", self.inner.weekday())
    }

    /// Number of days in this date's month.
    fn days_in_month(&self) -> i32 {
        self.inner.days_in_month()
    }

    /// Day of the year (1-based).
    fn day_of_year(&self) -> i32 {
        self.inner.day_of_year()
    }

    /// Whether the date falls in a leap year.
    fn is_leap_year(&self) -> bool {
        self.inner.date_has_leap_year()
    }

    /// Last day of this date's month.
    fn end_of_month(&self) -> Self {
        Self {
            inner: QsDate::end_of_month(self.inner),
        }
    }

    /// Advances the date by `n` units (`TimeUnit` or string).
    fn advance(&self, n: i32, units: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: self
                .inner
                .advance(n, extract_time_unit(units)?)
                .map_err(qs_err)?,
        })
    }

    /// Adds a [`Period`] (or period string like `"6M"`).
    fn add_period(&self, period: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: self.inner.add_period(extract_period(period)?),
        })
    }

    /// Formats the date; `fmt` follows chrono's `strftime` syntax.
    #[pyo3(signature = (fmt = "%Y-%m-%d"))]
    #[allow(clippy::wrong_self_convention)]
    fn to_str(&self, fmt: &str) -> String {
        self.inner.to_str(fmt)
    }

    /// Converts to a Python `datetime.date`.
    #[allow(clippy::wrong_self_convention)]
    fn to_datetime<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDate>> {
        PyDate::new(
            py,
            self.inner.year(),
            u8::try_from(self.inner.month()).unwrap_or(1),
            u8::try_from(self.inner.day()).unwrap_or(1),
        )
    }

    /// `date + n` adds days; `date + Period` (or `"6M"`) adds a period.
    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(days) = other.extract::<i64>() {
            return Ok(Self {
                inner: self.inner + days,
            });
        }
        Ok(Self {
            inner: self.inner + extract_period(other)?,
        })
    }

    /// `date - date` returns days; `date - n` / `date - Period` returns a date.
    fn __sub__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        if let Ok(d) = other.extract::<Self>() {
            return (self.inner - d.inner).into_py_any(py);
        }
        if let Ok(days) = other.extract::<i64>() {
            return Self {
                inner: self.inner - days,
            }
            .into_py_any(py);
        }
        Self {
            inner: self.inner - extract_period(other)?,
        }
        .into_py_any(py)
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __repr__(&self) -> String {
        format!("Date('{}')", self.inner)
    }
}
