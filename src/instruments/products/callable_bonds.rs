//! Stepped coupon bonds and issuer call schedules.

use crate::{
    common::conversion::{
        extract_business_day_convention, extract_calendar, extract_currency, extract_date,
        extract_date_generation_rule, extract_day_counter, extract_frequency, from_py, qs_err,
    },
    instruments::coupons::CouponDefinition,
    pricing::extension::{Instrument, Trade},
};
use pyo3::prelude::*;
use quantsupport::prelude::{
    BusinessDayConvention, Calendar, CallScheduleEntry as QsCallScheduleEntry, Currency, Date,
    DateGenerationRule, DayCounter, Frequency, MakeInstrument, MakeSteppedCouponBond, Recorded,
    SteppedCouponBondTrade,
};

/// One dated issuer call in a callable bond's schedule.
#[pyclass(
    module = "quantsupport",
    name = "CallScheduleEntry",
    from_py_object,
    frozen
)]
#[derive(Clone)]
pub struct CallScheduleEntry {
    pub inner: QsCallScheduleEntry,
}

#[pymethods]
impl CallScheduleEntry {
    #[new]
    #[pyo3(signature = (date = None, strike = 100.0, start_date = None, end_date = None))]
    fn new(
        date: Option<&Bound<'_, PyAny>>,
        strike: f64,
        start_date: Option<&Bound<'_, PyAny>>,
        end_date: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        if date.is_some() && start_date.is_some() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "specify date or start_date, not both",
            ));
        }
        let start = date.or(start_date).ok_or_else(|| {
            pyo3::exceptions::PyValueError::new_err("date or start_date is required")
        })?;
        let start = extract_date(start)?;
        let inner = match end_date {
            Some(end) => QsCallScheduleEntry::window(start, extract_date(end)?, strike),
            None => QsCallScheduleEntry::new(start, strike),
        };
        inner.validate().map_err(qs_err)?;
        Ok(Self { inner })
    }

    /// Builds a validated native call entry from a dict.
    #[staticmethod]
    fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        let inner: QsCallScheduleEntry = from_py(obj, "call schedule entry")?;
        inner.validate().map_err(qs_err)?;
        Ok(Self { inner })
    }

    /// Creates an inclusive issuer-call window.
    #[staticmethod]
    fn window(
        start_date: &Bound<'_, PyAny>,
        end_date: &Bound<'_, PyAny>,
        strike: f64,
    ) -> PyResult<Self> {
        Self::new(None, strike, Some(start_date), Some(end_date))
    }

    /// Returns the native JSON-compatible schema.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(py, &self.inner).map_err(qs_err)
    }

    /// Inclusive first exercise date.
    #[getter]
    fn start_date(&self) -> crate::time::Date {
        self.date()
    }

    /// Inclusive final exercise date.
    #[getter]
    fn end_date(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.inner.end_date(),
        }
    }

    /// Whether a date is inside the inclusive exercise window.
    fn contains(&self, date: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.inner.contains(extract_date(date)?))
    }

    /// Issuer call date.
    #[getter]
    fn date(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.inner.date(),
        }
    }

    /// Call strike per bond units, excluding same-day coupon and amortization.
    #[getter]
    fn strike(&self) -> f64 {
        self.inner.strike()
    }
}

/// A callable bond with positional coupon and outstanding-notional schedules.
#[pyclass(module = "quantsupport", name = "SteppedCouponBond", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct SteppedCouponBond {
    pub identifier: String,
    pub start_date: Date,
    pub maturity_date: Date,
    pub notional: f64,
    pub units: f64,
    pub currency: Currency,
    pub payment_frequency: Frequency,
    pub coupon_day_counter: DayCounter,
    pub coupons: Vec<CouponDefinition>,
    pub notional_percentages: Vec<f64>,
    pub call_schedule: Vec<CallScheduleEntry>,
    pub calendar: Option<Calendar>,
    pub business_day_convention: Option<BusinessDayConvention>,
    pub date_generation_rule: Option<DateGenerationRule>,
    pub end_of_month: Option<bool>,
    pub first_coupon_date: Option<Date>,
    pub next_to_last_coupon_date: Option<Date>,
    pub termination_date_convention: Option<BusinessDayConvention>,
}

impl SteppedCouponBond {
    /// Builds the AD-enabled native trade consumed by the callable engines.
    pub fn build_trade_dual(&self, position: &Trade) -> PyResult<SteppedCouponBondTrade<Recorded>> {
        let mut builder = MakeSteppedCouponBond::<Recorded>::default()
            .with_identifier(self.identifier.clone())
            .with_start_date(self.start_date)
            .with_maturity_date(self.maturity_date)
            .with_notional(position.notional().unwrap_or(self.notional))
            .with_units(self.units)
            .with_currency(self.currency)
            .with_payment_frequency(self.payment_frequency)
            .with_coupon_day_counter(self.coupon_day_counter)
            .with_coupons(
                self.coupons
                    .iter()
                    .map(|coupon| coupon.inner.clone().into())
                    .collect(),
            )
            .with_notional_percentages(self.notional_percentages.clone())
            .with_call_schedule(self.call_schedule.iter().map(|call| call.inner).collect());
        if let Some(calendar) = &self.calendar {
            builder = builder.with_calendar(calendar.clone());
        }
        if let Some(convention) = self.business_day_convention {
            builder = builder.with_business_day_convention(convention);
        }
        if let Some(rule) = self.date_generation_rule {
            builder = builder.with_date_generation_rule(rule);
        }
        if let Some(enabled) = self.end_of_month {
            builder = builder.with_end_of_month(enabled);
        }
        if let Some(date) = self.first_coupon_date {
            builder = builder.with_first_coupon_date(date);
        }
        if let Some(date) = self.next_to_last_coupon_date {
            builder = builder.with_next_to_last_coupon_date(date);
        }
        if let Some(convention) = self.termination_date_convention {
            builder = builder.with_termination_date_convention(convention);
        }
        let instrument = builder.build().map_err(qs_err)?;
        let mut trade = SteppedCouponBondTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
            position.bond_anchor()?,
        );
        if let Some(date) = position.settlement_date() {
            trade = trade.with_settlement_date(date);
        }
        if let Some(day_counter) = position.spread_day_counter() {
            trade = trade.with_spread_day_counter(day_counter);
        }
        Ok(trade)
    }
}

#[pymethods]
impl SteppedCouponBond {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        notional,
        currency,
        coupons,
        notional_percentages,
        call_schedule = None,
        units = 100.0,
        payment_frequency = None,
        coupon_day_counter = None,
        calendar = None,
        business_day_convention = None,
        date_generation_rule = None,
        end_of_month = None,
        first_coupon_date = None,
        next_to_last_coupon_date = None,
        termination_date_convention = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        currency: &Bound<'_, PyAny>,
        coupons: &Bound<'_, PyAny>,
        notional_percentages: Vec<f64>,
        call_schedule: Option<Vec<Bound<'_, PyAny>>>,
        units: f64,
        payment_frequency: Option<&Bound<'_, PyAny>>,
        coupon_day_counter: Option<&Bound<'_, PyAny>>,
        calendar: Option<&Bound<'_, PyAny>>,
        business_day_convention: Option<&Bound<'_, PyAny>>,
        date_generation_rule: Option<&Bound<'_, PyAny>>,
        end_of_month: Option<bool>,
        first_coupon_date: Option<&Bound<'_, PyAny>>,
        next_to_last_coupon_date: Option<&Bound<'_, PyAny>>,
        termination_date_convention: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let coupons = CouponDefinition::list_from_py(coupons, "SteppedCouponBond.coupons")?;
        if coupons.is_empty() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "coupons cannot be empty",
            ));
        }
        if notional_percentages.is_empty() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "notional_percentages cannot be empty",
            ));
        }
        let call_schedule = call_schedule
            .unwrap_or_default()
            .iter()
            .map(|obj| {
                obj.extract::<CallScheduleEntry>()
                    .or_else(|_| CallScheduleEntry::from_dict(obj))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                notional,
                units,
                currency: extract_currency(currency)?,
                payment_frequency: payment_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
                coupon_day_counter: coupon_day_counter
                    .map(extract_day_counter)
                    .transpose()?
                    .unwrap_or(DayCounter::Actual365),
                coupons,
                notional_percentages,
                call_schedule,
                calendar: calendar.map(extract_calendar).transpose()?,
                business_day_convention: business_day_convention
                    .map(extract_business_day_convention)
                    .transpose()?,
                date_generation_rule: date_generation_rule
                    .map(extract_date_generation_rule)
                    .transpose()?,
                end_of_month,
                first_coupon_date: first_coupon_date.map(extract_date).transpose()?,
                next_to_last_coupon_date: next_to_last_coupon_date.map(extract_date).transpose()?,
                termination_date_convention: termination_date_convention
                    .map(extract_business_day_convention)
                    .transpose()?,
            }),
        )
    }

    /// Returns constructor fields with native nested coupon and call schemas.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let value = serde_json::json!({
            "identifier": self.identifier,
            "start_date": self.start_date,
            "maturity_date": self.maturity_date,
            "notional": self.notional,
            "units": self.units,
            "currency": self.currency,
            "payment_frequency": self.payment_frequency,
            "coupon_day_counter": self.coupon_day_counter,
            "coupons": self.coupons.iter().map(CouponDefinition::specification).collect::<PyResult<Vec<_>>>()?,
            "notional_percentages": self.notional_percentages,
            "call_schedule": self.call_schedule.iter().map(|call| call.inner).collect::<Vec<_>>(),
            "calendar": self.calendar,
            "business_day_convention": self.business_day_convention,
            "date_generation_rule": self.date_generation_rule,
            "end_of_month": self.end_of_month,
            "first_coupon_date": self.first_coupon_date,
            "next_to_last_coupon_date": self.next_to_last_coupon_date,
            "termination_date_convention": self.termination_date_convention,
        });
        pythonize::pythonize(py, &value).map_err(qs_err)
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { SteppedCouponBond, this, py;
    start_date: crate::time::Date => crate::time::Date { inner: this.start_date };
    maturity_date: crate::time::Date => crate::time::Date { inner: this.maturity_date };
    notional: f64 => this.notional;
    units: f64 => this.units;
    currency: crate::common::enums::Currency => this.currency.into();
    payment_frequency: crate::common::enums::Frequency => this.payment_frequency.into();
    coupon_day_counter: crate::common::enums::DayCounter => this.coupon_day_counter.into();
    coupons: PyResult<Vec<Py<PyAny>>> => this.coupons.iter().map(|coupon| coupon.to_python(py)).collect();
    notional_percentages: Vec<f64> => this.notional_percentages.clone();
    call_schedule: Vec<CallScheduleEntry> => this.call_schedule.clone();
    calendar: Option<crate::time::Calendar> => this.calendar.clone().map(|value| crate::time::Calendar { inner: value.clone() });
    business_day_convention: Option<crate::common::enums::BusinessDayConvention> => this.business_day_convention.map(|value| value.into());
    date_generation_rule: Option<crate::common::enums::DateGenerationRule> => this.date_generation_rule.map(|value| value.into());
    end_of_month: Option<bool> => this.end_of_month;
    first_coupon_date: Option<crate::time::Date> => this.first_coupon_date.map(|value| crate::time::Date { inner: value });
    next_to_last_coupon_date: Option<crate::time::Date> => this.next_to_last_coupon_date.map(|value| crate::time::Date { inner: value });
    termination_date_convention: Option<crate::common::enums::BusinessDayConvention> => this.termination_date_convention.map(|value| value.into());
}
