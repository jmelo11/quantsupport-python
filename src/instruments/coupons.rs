//! Native coupon cashflows and composable payoff operations.

use pyo3::{
    pyclass, pymethods,
    types::{PyAnyMethods, PyDictMethods},
    Bound, Py, PyAny, PyResult, Python,
};
use quantsupport::instruments::cashflows::{
    cashflow::Cashflow,
    coupons::{LinearCoupon, NonLinearCoupon},
    fixedratecoupon::FixedRateCoupon as QsFixed,
    floatingratecoupon::FloatingRateCoupon as QsFloating,
    optionembeddedcoupon::OptionEmbeddedCoupon as QsOption,
    payoffops::PayoffOps as QsPayoff,
};
use quantsupport::prelude::{CashflowType, Date as QsDate, InterestRate as QsRate, RateDefinition};

use crate::common::conversion::{
    at_path, expect_dict, extract_compounding, extract_date, extract_day_counter,
    extract_frequency, extract_market_index, from_py, qs_err,
};
use crate::common::enums::{
    Compounding as PyCompounding, DayCounter as PyDayCounter, Frequency as PyFrequency, MarketIndex,
};
use crate::time::Date;

/// An annual interest rate with the native day-count and compounding conventions.
///
/// Parameters
/// ----------
/// rate : float
///     Annual decimal rate, for example 0.06 for 6%.
/// day_counter : DayCounter, optional
///     Defaults to Actual360.
/// compounding : Compounding, optional
///     Defaults to Simple.
/// frequency : Frequency, optional
///     Defaults to Annual.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct InterestRate {
    inner: QsRate<f64>,
}

fn rate_definition(
    day_counter: Option<&Bound<'_, PyAny>>,
    compounding: Option<&Bound<'_, PyAny>>,
    frequency: Option<&Bound<'_, PyAny>>,
) -> PyResult<RateDefinition> {
    let defaults = RateDefinition::default();
    Ok(RateDefinition::new(
        day_counter
            .map(extract_day_counter)
            .transpose()?
            .unwrap_or(defaults.day_counter()),
        compounding
            .map(extract_compounding)
            .transpose()?
            .unwrap_or(defaults.compounding()),
        frequency
            .map(extract_frequency)
            .transpose()?
            .unwrap_or(defaults.frequency()),
    ))
}

#[pymethods]
impl InterestRate {
    #[new]
    #[pyo3(signature = (rate, day_counter = None, compounding = None, frequency = None))]
    fn new(
        rate: f64,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        require_finite_input(rate)?;
        Ok(Self {
            inner: QsRate::from_rate_definition(
                rate,
                rate_definition(day_counter, compounding, frequency)?,
            ),
        })
    }

    /// Convert a compound factor over two dates into an annual decimal rate.
    #[staticmethod]
    #[pyo3(signature = (compound_factor, start, end, day_counter = None, compounding = None, frequency = None))]
    fn implied_rate(
        compound_factor: f64,
        start: &Bound<'_, PyAny>,
        end: &Bound<'_, PyAny>,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let definition = rate_definition(day_counter, compounding, frequency)?;
        let years = definition
            .day_counter()
            .year_fraction(extract_date(start)?, extract_date(end)?);
        let rate = definition
            .rate_from_factor(compound_factor, years)
            .map_err(qs_err)?;
        Ok(Self {
            inner: QsRate::from_rate_definition(rate, definition),
        })
    }

    #[getter]
    fn rate(&self) -> f64 {
        self.inner.rate()
    }
    #[getter]
    fn day_counter(&self) -> PyDayCounter {
        self.inner.day_counter().into()
    }
    #[getter]
    fn compounding(&self) -> PyCompounding {
        self.inner.compounding().into()
    }
    #[getter]
    fn frequency(&self) -> PyFrequency {
        self.inner.frequency().into()
    }
    fn compound_factor(&self, start: &Bound<'_, PyAny>, end: &Bound<'_, PyAny>) -> PyResult<f64> {
        Ok(self
            .inner
            .compound_factor(extract_date(start)?, extract_date(end)?))
    }
    fn discount_factor(&self, start: &Bound<'_, PyAny>, end: &Bound<'_, PyAny>) -> PyResult<f64> {
        Ok(self
            .inner
            .discount_factor(extract_date(start)?, extract_date(end)?))
    }
    /// Returns the native interest-rate value and rate definition.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        crate::common::representation::to_dict(py, &self.inner)
    }

    /// Restores the native interest-rate dictionary.
    #[staticmethod]
    fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: from_py(obj, "interest rate")?,
        })
    }
}

fn require_finite_input(value: f64) -> PyResult<()> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(crate::common::errors::invalid_value(
            "Coupon rates, spreads, fixings, and payoff constants must be finite",
        ))
    }
}

/// The native payoff expression evaluated on one index fixing.
///
/// Index and Const are leaves. Max, Min, Times, Plus, and Minus compose them.
/// Arithmetic operators also construct expressions; min() and max() apply bounds.
/// OptionEmbeddedCoupon pays notional * accrual * (payoff.eval(fixing) + spread).
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct PayoffOps {
    inner: QsPayoff,
}
impl PayoffOps {
    fn extract_payoff(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(payoff) = obj.extract::<Self>() {
            return Ok(payoff);
        }
        if let Ok(value) = obj.extract::<f64>() {
            require_finite_input(value)?;
            return Ok(Self {
                inner: QsPayoff::Const(value),
            });
        }
        Ok(Self {
            inner: from_py(obj, "payoff operations")?,
        })
    }
    fn combine_payoffs(
        &self,
        other: &Bound<'_, PyAny>,
        payoff_operation: fn(Box<QsPayoff>, Box<QsPayoff>) -> QsPayoff,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: payoff_operation(
                Box::new(self.inner.clone()),
                Box::new(Self::extract_payoff(other)?.inner),
            ),
        })
    }
}
#[pymethods]
#[allow(non_snake_case)]
impl PayoffOps {
    /// The observed index fixing before applying bounds or adding the coupon spread.
    #[classattr]
    fn Index() -> Self {
        Self {
            inner: QsPayoff::Index,
        }
    }
    /// A fixed decimal amount independent of the index fixing.
    #[staticmethod]
    fn Const(value: f64) -> PyResult<Self> {
        require_finite_input(value)?;
        Ok(Self {
            inner: QsPayoff::Const(value),
        })
    }
    /// Use the higher of two payoff expressions, for example to floor a floating rate.
    #[staticmethod]
    fn Max(left: &Bound<'_, PyAny>, right: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::extract_payoff(left)?.combine_payoffs(right, QsPayoff::Max)
    }
    /// Use the lower of two payoff expressions, for example to cap a floating rate.
    #[staticmethod]
    fn Min(left: &Bound<'_, PyAny>, right: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::extract_payoff(left)?.combine_payoffs(right, QsPayoff::Min)
    }
    /// Multiply two expressions, for example an index and its participation factor.
    #[staticmethod]
    fn Times(left: &Bound<'_, PyAny>, right: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::extract_payoff(left)?.combine_payoffs(right, QsPayoff::Times)
    }
    /// Add the two payoff expressions at the same fixing.
    #[staticmethod]
    fn Plus(left: &Bound<'_, PyAny>, right: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::extract_payoff(left)?.combine_payoffs(right, QsPayoff::Plus)
    }
    /// Subtract the right payoff from the left at the same fixing.
    #[staticmethod]
    fn Minus(left: &Bound<'_, PyAny>, right: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::extract_payoff(left)?.combine_payoffs(right, QsPayoff::Minus)
    }
    /// Cap the current payoff at the value of the other expression.
    fn min(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.combine_payoffs(other, QsPayoff::Min)
    }
    /// Floor the current payoff at the value of the other expression.
    fn max(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.combine_payoffs(other, QsPayoff::Max)
    }
    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.combine_payoffs(other, QsPayoff::Plus)
    }
    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: QsPayoff::Plus(
                Box::new(Self::extract_payoff(other)?.inner),
                Box::new(self.inner.clone()),
            ),
        })
    }
    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.combine_payoffs(other, QsPayoff::Minus)
    }
    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: QsPayoff::Minus(
                Box::new(Self::extract_payoff(other)?.inner),
                Box::new(self.inner.clone()),
            ),
        })
    }
    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.combine_payoffs(other, QsPayoff::Times)
    }
    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.combine_payoffs(other, QsPayoff::Times)
    }
    /// Evaluates the native expression at a decimal index fixing.
    fn eval(&self, index_fixing: f64) -> PyResult<f64> {
        require_finite_input(index_fixing)?;
        self.inner.eval(index_fixing).map_err(qs_err)
    }
    /// Reconstructs the native expression tree from its serialized representation.
    #[staticmethod]
    fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::extract_payoff(obj)
    }
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        crate::common::representation::to_dict(py, &self.inner)
    }
}

/// Native fixed-rate coupon. Omit dates for a schedule-builder template.
///
/// Parameters
/// ----------
/// rate : InterestRate
///     Fixed annual rate and conventions.
/// notional : float, optional
///     Coupon principal; defaults to a unit template. Builders supply the schedule balance.
/// accrual_start_date, accrual_end_date, payment_date : Date, optional
///     Supply all three to create a dated coupon. Builders supply generated dates.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct FixedRateCoupon {
    inner: QsFixed<f64>,
}
#[pymethods]
impl FixedRateCoupon {
    #[new]
    #[pyo3(signature = (rate, notional = 1.0, accrual_start_date = None, accrual_end_date = None, payment_date = None))]
    fn new(
        rate: &Bound<'_, PyAny>,
        notional: f64,
        accrual_start_date: Option<&Bound<'_, PyAny>>,
        accrual_end_date: Option<&Bound<'_, PyAny>>,
        payment_date: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let rate = if let Ok(rate) = rate.extract::<InterestRate>() {
            rate.inner
        } else if let Ok(rate) = rate.extract::<f64>() {
            QsRate::from_rate_definition(rate, RateDefinition::default())
        } else {
            from_py(rate, "interest rate")?
        };
        require_finite_input(rate.rate())?;
        let (start, end, payment) =
            coupon_dates(notional, accrual_start_date, accrual_end_date, payment_date)?;
        Ok(Self {
            inner: QsFixed::new(notional, Box::new(rate), start, end, payment),
        })
    }
    #[getter]
    fn rate(&self) -> InterestRate {
        InterestRate {
            inner: *self.inner.rate(),
        }
    }
}

/// Native floating coupon paying the index fixing plus spread.
///
/// Parameters
/// ----------
/// index : MarketIndex
///     Interest rate index used to resolve historical fixings and future forwards.
/// spread : float, optional
///     Decimal annual spread added to the index; defaults to zero.
/// day_counter : DayCounter, optional
///     Accrual basis; defaults to the index convention.
/// notional : float, optional
///     Coupon principal; defaults to a unit schedule template.
/// accrual_start_date, accrual_end_date, payment_date : Date, optional
///     Supply all three for a dated coupon. Builders supply generated dates.
/// fixing : float, optional
///     Resolved observation for a standalone dated coupon.
///
/// Raises
/// ------
/// QuantSupportValueError
///     If the index lacks interest rate conventions, even with an explicit day count.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct FloatingRateCoupon {
    inner: QsFloating<f64>,
}
#[pymethods]
impl FloatingRateCoupon {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (index, spread = 0.0, day_counter = None, notional = 1.0,
        accrual_start_date = None, accrual_end_date = None, payment_date = None, fixing = None))]
    fn new(
        index: &Bound<'_, PyAny>,
        spread: f64,
        day_counter: Option<&Bound<'_, PyAny>>,
        notional: f64,
        accrual_start_date: Option<&Bound<'_, PyAny>>,
        accrual_end_date: Option<&Bound<'_, PyAny>>,
        payment_date: Option<&Bound<'_, PyAny>>,
        fixing: Option<f64>,
    ) -> PyResult<Self> {
        require_finite_input(spread)?;
        let (start, end, payment) =
            coupon_dates(notional, accrual_start_date, accrual_end_date, payment_date)?;
        let mut coupon = QsFloating::new(
            notional,
            spread,
            extract_market_index(index)?,
            start,
            end,
            payment,
        )
        .map_err(qs_err)?;
        if let Some(day_counter) = day_counter {
            coupon = coupon.with_day_counter(extract_day_counter(day_counter)?);
        }
        if let Some(fixing) = fixing {
            require_finite_input(fixing)?;
            coupon.set_fixing(fixing);
        }
        Ok(Self { inner: coupon })
    }
    #[getter]
    fn index(&self) -> MarketIndex {
        MarketIndex::from(self.inner.market_index().clone())
    }
    #[getter]
    fn spread(&self) -> f64 {
        self.inner.spread()
    }
    #[getter]
    fn fixing(&self) -> Option<f64> {
        self.inner.fixing()
    }
    #[getter]
    fn day_counter(&self) -> PyDayCounter {
        self.inner.day_counter().into()
    }
}

/// Native coupon with a custom payoff expression.
///
/// Parameters
/// ----------
/// index : MarketIndex
///     Observation supplied to the payoff expression.
/// payoff : PayoffOps
///     Annual rate expression. Include a lending margin inside this expression
///     when a cap or floor should apply to the all-in rate.
/// spread : float, optional
///     Additional spread added after evaluating the expression; defaults to zero.
/// day_counter : DayCounter, optional
///     Accrual basis; defaults to the index convention.
/// notional : float, optional
///     Coupon principal; defaults to a unit schedule template.
/// accrual_start_date, accrual_end_date, payment_date : Date, optional
///     Supply all three for a dated coupon. Builders supply generated dates.
/// fixing : float, optional
///     Resolved observation for a standalone dated coupon.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct OptionEmbeddedCoupon {
    inner: QsOption<f64>,
}
#[pymethods]
impl OptionEmbeddedCoupon {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (index, payoff, spread = 0.0, day_counter = None, notional = 1.0,
        accrual_start_date = None, accrual_end_date = None, payment_date = None, fixing = None))]
    fn new(
        index: &Bound<'_, PyAny>,
        payoff: &Bound<'_, PyAny>,
        spread: f64,
        day_counter: Option<&Bound<'_, PyAny>>,
        notional: f64,
        accrual_start_date: Option<&Bound<'_, PyAny>>,
        accrual_end_date: Option<&Bound<'_, PyAny>>,
        payment_date: Option<&Bound<'_, PyAny>>,
        fixing: Option<f64>,
    ) -> PyResult<Self> {
        require_finite_input(spread)?;
        let (start, end, payment) =
            coupon_dates(notional, accrual_start_date, accrual_end_date, payment_date)?;
        let mut coupon = QsOption::new(
            notional,
            extract_market_index(index)?,
            spread,
            start,
            end,
            payment,
            PayoffOps::extract_payoff(payoff)?.inner,
        );
        if let Some(day_counter) = day_counter {
            coupon = coupon.with_day_counter(extract_day_counter(day_counter)?);
        }
        CashflowType::OptionEmbeddedCoupon(coupon.clone())
            .validate_coupon()
            .map_err(qs_err)?;
        if let Some(fixing) = fixing {
            require_finite_input(fixing)?;
            coupon = coupon.with_fixing(fixing);
        }
        Ok(Self { inner: coupon })
    }
    #[getter]
    fn index(&self) -> MarketIndex {
        MarketIndex::from(self.inner.market_index().clone())
    }
    #[getter]
    fn spread(&self) -> f64 {
        self.inner.spread()
    }
    #[getter]
    fn fixing(&self) -> Option<f64> {
        self.inner.fixing()
    }
    #[getter]
    fn day_counter(&self) -> PyResult<PyDayCounter> {
        self.inner.day_counter().map(Into::into).map_err(qs_err)
    }
    #[getter]
    fn payoff(&self) -> PayoffOps {
        PayoffOps {
            inner: self.inner.payoff_ops().clone(),
        }
    }
}

fn coupon_dates(
    notional: f64,
    start: Option<&Bound<'_, PyAny>>,
    end: Option<&Bound<'_, PyAny>>,
    payment: Option<&Bound<'_, PyAny>>,
) -> PyResult<(QsDate, QsDate, QsDate)> {
    if !notional.is_finite() || notional <= 0.0 {
        return Err(crate::common::errors::invalid_value(
            "Coupon notional must be positive and finite",
        ));
    }
    match (start, end, payment) {
        (None, None, None) => {
            let date = QsDate::new(1970, 1, 1);
            Ok((date, date, date))
        }
        (Some(start), Some(end), Some(payment)) => {
            let dates = (
                extract_date(start)?,
                extract_date(end)?,
                extract_date(payment)?,
            );
            if dates.1 <= dates.0 || dates.2 < dates.1 {
                return Err(crate::common::errors::invalid_value(
                    "Coupon dates require start < end <= payment",
                ));
            }
            Ok(dates)
        }
        _ => Err(crate::common::errors::invalid_value(
            "Supply all three coupon dates, or omit them for a schedule template",
        )),
    }
}

macro_rules! coupon_methods {
    ($name:ident,$variant:ident) => {
        #[pymethods]
        impl $name {
            /// Loads a tagged coupon specification returned by to_dict().
            #[staticmethod]
            fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
                match extract_coupon(obj)? {
                    CashflowType::$variant(inner) => Ok(Self { inner }),
                    _ => Err(pyo3::exceptions::PyTypeError::new_err(concat!(
                        "Expected ",
                        stringify!($name)
                    ))),
                }
            }
            /// Principal earning interest for this coupon's accrual period.
            #[getter]
            fn notional(&self) -> f64 {
                self.inner.notional()
            }
            #[getter]
            fn accrual_start_date(&self) -> Date {
                Date::from(self.inner.accrual_start_date())
            }
            #[getter]
            fn accrual_end_date(&self) -> Date {
                Date::from(self.inner.accrual_end_date())
            }
            #[getter]
            fn payment_date(&self) -> Date {
                Date::from(self.inner.payment_date())
            }
            /// Interest due on the full contractual accrual period, before any trade sign.
            /// A floating coupon requires its index fixing to be known.
            fn amount(&self) -> PyResult<f64> {
                self.inner.amount().map_err(qs_err)
            }
            /// Earned interest in the clipped contractual overlap; reversed dates error.
            /// Resolved floating observations are required for nonzero accrual.
            fn accrued_amount(
                &self,
                start: &Bound<'_, PyAny>,
                end: &Bound<'_, PyAny>,
            ) -> PyResult<f64> {
                self.inner
                    .accrued_amount(extract_date(start)?, extract_date(end)?)
                    .map_err(qs_err)
            }
            fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                pythonize::pythonize(
                    py,
                    &coupon_specification(&CashflowType::$variant(self.inner.clone()))?,
                )
                .map_err(qs_err)
            }
        }
    };
}
coupon_methods!(FixedRateCoupon, FixedRateCoupon);
coupon_methods!(FloatingRateCoupon, FloatingRateCoupon);
coupon_methods!(OptionEmbeddedCoupon, OptionEmbeddedCoupon);

/// Read a flat coupon sequence and identify the failing entry in errors.
pub fn extract_coupons(obj: &Bound<'_, PyAny>, path: &str) -> PyResult<Vec<CashflowType<f64>>> {
    let values = obj.extract::<Vec<Bound<'_, PyAny>>>().map_err(|cause| {
        let error = crate::common::errors::invalid_type(
            obj,
            "a flat sequence of coupon objects or tagged dicts",
            None,
        );
        error.set_cause(obj.py(), Some(cause));
        at_path(obj.py(), path, error)
    })?;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            extract_coupon(value)
                .map_err(|error| at_path(obj.py(), &format!("{path}[{index}]"), error))
        })
        .collect()
}

/// Returns an independent Python coupon with the native contractual terms.
pub fn coupon_to_python(cashflow: &CashflowType<f64>, py: Python<'_>) -> PyResult<Py<PyAny>> {
    match cashflow {
        CashflowType::FixedRateCoupon(inner) => Py::new(
            py,
            FixedRateCoupon {
                inner: inner.clone(),
            },
        )
        .map(Py::into_any),
        CashflowType::FloatingRateCoupon(inner) => Py::new(
            py,
            FloatingRateCoupon {
                inner: inner.clone(),
            },
        )
        .map(Py::into_any),
        CashflowType::OptionEmbeddedCoupon(inner) => Py::new(
            py,
            OptionEmbeddedCoupon {
                inner: inner.clone(),
            },
        )
        .map(Py::into_any),
        _ => Err(crate::common::errors::invalid_value(
            "Expected a contractual coupon",
        )),
    }
}

/// Read either a bound native coupon or a tagged dictionary into the library cashflow.
fn extract_coupon(obj: &Bound<'_, PyAny>) -> PyResult<CashflowType<f64>> {
    if let Ok(coupon) = obj.extract::<FixedRateCoupon>() {
        return Ok(CashflowType::FixedRateCoupon(coupon.inner));
    }
    if let Ok(coupon) = obj.extract::<FloatingRateCoupon>() {
        return Ok(CashflowType::FloatingRateCoupon(coupon.inner));
    }
    if let Ok(coupon) = obj.extract::<OptionEmbeddedCoupon>() {
        return Ok(CashflowType::OptionEmbeddedCoupon(coupon.inner));
    }
    let specification = expect_dict(
        obj,
        "coupon (expected a coupon object or tagged dict; use a flat coupon list)",
    )?;
    if specification.len() != 1 {
        return Err(pyo3::exceptions::PyValueError::new_err(
            "A coupon specification requires one cashflow kind",
        ));
    }
    let (kind, terms) = specification
        .iter()
        .next()
        .ok_or_else(|| crate::common::errors::invalid_value("Missing coupon kind"))?;
    let kind: String = kind.extract()?;
    let terms = expect_dict(&terms, &format!("{kind} coupon terms"))
        .map_err(|error| crate::common::errors::context(obj.py(), error, None, Some(&kind)))?;
    let py = obj.py();
    // Compact legacy JSON remains readable; all new output preserves native payoff trees.
    if (kind == "Floating" || kind == "FloatingRateCoupon")
        && (terms.contains("floor")? || terms.contains("cap")?)
    {
        let index = terms
            .get_item("index")?
            .ok_or_else(|| crate::common::errors::invalid_value("Missing coupon index"))?;
        let spread = terms
            .get_item("spread")?
            .map(|field_value| field_value.extract::<f64>())
            .transpose()?
            .unwrap_or(0.0);
        let bound = |name| -> PyResult<Option<f64>> {
            terms
                .get_item(name)?
                .filter(|field_value| !field_value.is_none())
                .map(|field_value| field_value.extract())
                .transpose()
        };
        let inner = CashflowType::floating(
            extract_market_index(&index)?,
            spread,
            bound("floor")?,
            bound("cap")?,
        )
        .map_err(qs_err)?;
        inner.validate_coupon().map_err(qs_err)?;
        let day_counter = terms
            .get_item("day_counter")?
            .filter(|value| !value.is_none())
            .map(|value| extract_day_counter(&value))
            .transpose()?;
        let inner = match (inner, day_counter) {
            (CashflowType::FloatingRateCoupon(coupon), Some(basis)) => {
                CashflowType::FloatingRateCoupon(coupon.with_day_counter(basis))
            }
            (CashflowType::OptionEmbeddedCoupon(coupon), Some(basis)) => {
                CashflowType::OptionEmbeddedCoupon(coupon.with_day_counter(basis))
            }
            (coupon, _) => coupon,
        };
        return Ok(inner);
    }
    let value = match kind.as_str() {
        "Fixed" | "FixedRateCoupon" => py.get_type::<FixedRateCoupon>().call((), Some(terms))?,
        "Floating" | "FloatingRateCoupon" => {
            py.get_type::<FloatingRateCoupon>().call((), Some(terms))?
        }
        "OptionEmbeddedCoupon" => py
            .get_type::<OptionEmbeddedCoupon>()
            .call((), Some(terms))?,
        _ => {
            return Err(pyo3::exceptions::PyValueError::new_err(format!(
                "Unsupported coupon cashflow kind '{kind}'"
            )))
        }
    };
    extract_coupon(&value)
}

/// Serialize the contract with its original index, fixing and payoff, if present.
/// A unit template omits the placeholder dates that the maker later sets.
pub fn coupon_specification(cashflow: &CashflowType<f64>) -> PyResult<serde_json::Value> {
    let (coupon_kind, mut terms) = match cashflow {
        CashflowType::FixedRateCoupon(coupon) => (
            "FixedRateCoupon",
            serde_json::json!({
                "rate": coupon.rate(),
                "notional": coupon.notional(),
                "accrual_start_date": coupon.accrual_start_date(),
                "accrual_end_date": coupon.accrual_end_date(),
                "payment_date": coupon.payment_date(),
            }),
        ),
        CashflowType::FloatingRateCoupon(coupon) => (
            "FloatingRateCoupon",
            serde_json::json!({
                "index": coupon.market_index(),
                "spread": coupon.spread(),
                "day_counter": coupon.day_counter(),
                "fixing": coupon.fixing(),
                "notional": coupon.notional(),
                "accrual_start_date": coupon.accrual_start_date(),
                "accrual_end_date": coupon.accrual_end_date(),
                "payment_date": coupon.payment_date(),
            }),
        ),
        CashflowType::OptionEmbeddedCoupon(coupon) => (
            "OptionEmbeddedCoupon",
            serde_json::json!({
                "index": coupon.market_index(),
                "spread": coupon.spread(),
                "payoff": coupon.payoff_ops(),
                "day_counter": coupon.day_counter().map_err(qs_err)?,
                "fixing": coupon.fixing(),
                "notional": coupon.notional(),
                "accrual_start_date": coupon.accrual_start_date(),
                "accrual_end_date": coupon.accrual_end_date(),
                "payment_date": coupon.payment_date(),
            }),
        ),
        _ => {
            return Err(crate::common::errors::invalid_value(
                "Expected a native coupon cashflow",
            ))
        }
    };
    if terms["accrual_start_date"] == terms["accrual_end_date"] {
        if let Some(fields) = terms.as_object_mut() {
            for name in ["accrual_start_date", "accrual_end_date", "payment_date"] {
                fields.remove(name);
            }
        }
    }
    Ok(serde_json::json!({coupon_kind: terms}))
}

impl_dict_protocol!(
    InterestRate,
    PayoffOps,
    FixedRateCoupon,
    FloatingRateCoupon,
    OptionEmbeddedCoupon,
);
