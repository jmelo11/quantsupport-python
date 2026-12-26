//! Caps, floors, individual caplets and floorlets, and European swaptions.

use crate::{
    common::conversion::{
        extract_calendar, extract_cap_floor_type, extract_caplet_floorlet_type,
        extract_compounding, extract_currency, extract_date, extract_day_counter,
        extract_frequency, extract_market_index, extract_strike, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};
use pyo3::prelude::*;
use quantsupport::prelude::{
    Calendar, CapFloor as QsCapFloor, CapFloorTrade, CapFloorType,
    CapletFloorlet as QsCapletFloorlet, CapletFloorletTrade, CapletFloorletType, Compounding,
    Currency, Date, DayCounter, Frequency, MakeCapFloor, MakeInstrument, MarketIndex,
    RateDefinition, Recorded, Strike,
};

/// An interest-rate cap or floor.
#[pyclass(module = "quantsupport", name = "CapFloor", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct CapFloorPy {
    pub identifier: String,
    pub start_date: Date,
    pub maturity_date: Date,
    pub strike: f64,
    pub notional: f64,
    pub market_index: MarketIndex,
    pub currency: Currency,
    pub cap_floor_type: CapFloorType,
    pub frequency: Frequency,
    pub day_counter: Option<DayCounter>,
}

impl CapFloorPy {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<CapFloorTrade> {
        let mut builder = MakeCapFloor::default()
            .with_identifier(self.identifier.clone())
            .with_start_date(self.start_date)
            .with_maturity_date(self.maturity_date)
            .with_strike(self.strike)
            .with_notional(position.notional().unwrap_or(self.notional))
            .with_market_index(self.market_index.clone())
            .with_currency(self.currency)
            .with_side(position.side())
            .with_cap_floor_type(self.cap_floor_type)
            .with_frequency(self.frequency);
        if let Some(day_counter) = self.day_counter {
            let index_rate = self
                .market_index
                .rate_index_details()
                .map_err(qs_err)?
                .rate_definition();
            builder = builder.with_rate_definition(index_rate.with_day_counter(day_counter));
        }
        let instrument: QsCapFloor = builder.build().map_err(qs_err)?;
        Ok(CapFloorTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
        ))
    }
}

#[pymethods]
impl CapFloorPy {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        strike,
        notional,
        currency,
        market_index,
        cap_floor_type,
        frequency = None,
        day_counter = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        strike: f64,
        notional: f64,
        currency: &Bound<'_, PyAny>,
        market_index: &Bound<'_, PyAny>,
        cap_floor_type: &Bound<'_, PyAny>,
        frequency: Option<&Bound<'_, PyAny>>,
        day_counter: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                day_counter: day_counter.map(extract_day_counter).transpose()?,
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                strike,
                notional,
                market_index: extract_market_index(market_index)?,
                currency: extract_currency(currency)?,
                cap_floor_type: extract_cap_floor_type(cap_floor_type)?,
                frequency: frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Quarterly),
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { CapFloorPy, this, py;
    start_date: crate::time::Date => crate::time::Date { inner: this.start_date };
    maturity_date: crate::time::Date => crate::time::Date { inner: this.maturity_date };
    strike: f64 => this.strike;
    notional: f64 => this.notional;
    market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.market_index.clone() };
    currency: crate::common::enums::Currency => this.currency.into();
    cap_floor_type: crate::common::enums::CapFloorType => this.cap_floor_type.into();
    frequency: crate::common::enums::Frequency => this.frequency.into();
    day_counter: Option<crate::common::enums::DayCounter> => this.day_counter.map(Into::into);
}

#[pymethods]
impl CapFloorPy {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mut terms = serde_json::json!({
            "identifier": self.identifier,
            "start_date": self.start_date,
            "maturity_date": self.maturity_date,
            "strike": self.strike,
            "notional": self.notional,
            "market_index": self.market_index,
            "currency": self.currency,
            "cap_floor_type": self.cap_floor_type,
            "frequency": self.frequency,
        });
        if let Some(day_counter) = self.day_counter {
            terms["day_counter"] = serde_json::json!(day_counter);
        }
        pythonize::pythonize(py, &terms).map_err(qs_err)
    }
}

/// A single caplet or floorlet.
#[pyclass(module = "quantsupport", name = "CapletFloorlet", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct CapletFloorletPy {
    pub identifier: String,
    pub market_index: MarketIndex,
    pub currency: Currency,
    pub fixing_date: Date,
    pub start_accrual_date: Date,
    pub end_accrual_date: Date,
    pub payment_date: Date,
    pub payoff_type: CapletFloorletType,
    pub strike: Strike,
    pub day_counter: Option<DayCounter>,
}

impl CapletFloorletPy {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<CapletFloorletTrade> {
        let mut instrument = QsCapletFloorlet::new(
            self.identifier.clone(),
            self.market_index.clone(),
            self.currency,
            self.fixing_date,
            self.start_accrual_date,
            self.end_accrual_date,
            self.payment_date,
            self.payoff_type,
            self.strike,
        );
        if let Some(day_counter) = self.day_counter {
            instrument = instrument.with_day_counter(day_counter);
        }
        Ok(CapletFloorletTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(1.0),
            position.side(),
        ))
    }
}

#[pymethods]
impl CapletFloorletPy {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        fixing_date,
        start_accrual_date,
        end_accrual_date,
        payment_date,
        strike,
        currency,
        market_index,
        payoff_type,
        day_counter = None,
    ))]
    fn new(
        identifier: String,
        fixing_date: &Bound<'_, PyAny>,
        start_accrual_date: &Bound<'_, PyAny>,
        end_accrual_date: &Bound<'_, PyAny>,
        payment_date: &Bound<'_, PyAny>,
        strike: &Bound<'_, PyAny>,
        currency: &Bound<'_, PyAny>,
        market_index: &Bound<'_, PyAny>,
        payoff_type: &Bound<'_, PyAny>,
        day_counter: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                day_counter: day_counter.map(extract_day_counter).transpose()?,
                market_index: extract_market_index(market_index)?,
                currency: extract_currency(currency)?,
                fixing_date: extract_date(fixing_date)?,
                start_accrual_date: extract_date(start_accrual_date)?,
                end_accrual_date: extract_date(end_accrual_date)?,
                payment_date: extract_date(payment_date)?,
                payoff_type: extract_caplet_floorlet_type(payoff_type)?,
                strike: extract_strike(strike)?,
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { CapletFloorletPy, this, py;
    market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.market_index.clone() };
    currency: crate::common::enums::Currency => this.currency.into();
    fixing_date: crate::time::Date => crate::time::Date { inner: this.fixing_date };
    start_accrual_date: crate::time::Date => crate::time::Date { inner: this.start_accrual_date };
    end_accrual_date: crate::time::Date => crate::time::Date { inner: this.end_accrual_date };
    payment_date: crate::time::Date => crate::time::Date { inner: this.payment_date };
    payoff_type: crate::common::enums::CapletFloorletType => this.payoff_type.into();
    strike: PyResult<Py<PyAny>> => pythonize::pythonize(py, &this.strike).map(Bound::unbind).map_err(qs_err);
    day_counter: Option<crate::common::enums::DayCounter> => this.day_counter.map(Into::into);
}

#[pymethods]
impl CapletFloorletPy {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mut terms = serde_json::json!({
            "identifier": self.identifier,
            "market_index": self.market_index,
            "currency": self.currency,
            "fixing_date": self.fixing_date,
            "start_accrual_date": self.start_accrual_date,
            "end_accrual_date": self.end_accrual_date,
            "payment_date": self.payment_date,
            "payoff_type": self.payoff_type,
            "strike": self.strike,
        });
        if let Some(day_counter) = self.day_counter {
            terms["day_counter"] = serde_json::json!(day_counter);
        }
        pythonize::pythonize(py, &terms).map_err(qs_err)
    }
}

/// European option to enter a payer or receiver fixed/floating swap at expiry.
#[pyclass(module = "quantsupport", name = "EuropeanSwaption", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct EuropeanSwaption {
    identifier: String,
    expiry_date: Date,
    maturity_date: Date,
    strike: f64,
    notional: f64,
    currency: Currency,
    pub market_index: MarketIndex,
    swaption_type: quantsupport::prelude::SwaptionType,
    day_counter: DayCounter,
    compounding: Compounding,
    rate_frequency: Frequency,
    fixed_leg_frequency: Frequency,
    floating_leg_frequency: Frequency,
    calendar: Option<Calendar>,
}
impl EuropeanSwaption {
    pub fn build_trade_dual(
        &self,
        position: &Trade,
    ) -> PyResult<quantsupport::prelude::EuropeanSwaptionTrade<Recorded>> {
        let amount = position.notional().unwrap_or(self.notional);
        // Unit underlying: the trade carries the position notional applied by the pricer.
        let mut builder = quantsupport::prelude::MakeSwaption::<Recorded>::default()
            .with_identifier(self.identifier.clone())
            .with_expiry(self.expiry_date)
            .with_swap_tenor_date(self.maturity_date)
            .with_strike(self.strike)
            .with_notional(1.0)
            .with_currency(self.currency)
            .with_market_index(self.market_index.clone())
            .with_swaption_type(self.swaption_type)
            .with_rate_definition(RateDefinition::new(
                self.day_counter,
                self.compounding,
                self.rate_frequency,
            ))
            .with_fixed_leg_frequency(self.fixed_leg_frequency)
            .with_floating_leg_frequency(self.floating_leg_frequency);
        if let Some(calendar) = &self.calendar {
            builder = builder.with_calendar(calendar.clone());
        }
        let instrument = builder.build().map_err(qs_err)?;
        Ok(quantsupport::prelude::EuropeanSwaptionTrade::new(
            instrument,
            position.trade_date()?,
            amount,
            position.side(),
        ))
    }
}
#[pymethods]
impl EuropeanSwaption {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature=(identifier, expiry_date, maturity_date, strike, notional, currency, market_index,
        swaption_type=None, day_counter=None, compounding=None, rate_frequency=None,
        fixed_leg_frequency=None, floating_leg_frequency=None, calendar=None))]
    fn new(
        identifier: String,
        expiry_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        strike: f64,
        notional: f64,
        currency: &Bound<'_, PyAny>,
        market_index: &Bound<'_, PyAny>,
        swaption_type: Option<&Bound<'_, PyAny>>,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        rate_frequency: Option<&Bound<'_, PyAny>>,
        fixed_leg_frequency: Option<&Bound<'_, PyAny>>,
        floating_leg_frequency: Option<&Bound<'_, PyAny>>,
        calendar: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let expiry_date = extract_date(expiry_date)?;
        let maturity_date = extract_date(maturity_date)?;
        if !strike.is_finite()
            || !notional.is_finite()
            || notional < 0.0
            || expiry_date >= maturity_date
        {
            return Err(pyo3::exceptions::PyValueError::new_err("swaption requires finite strike, non-negative finite notional, and maturity after expiry"));
        }
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier,
                expiry_date,
                maturity_date,
                strike,
                notional,
                currency: extract_currency(currency)?,
                market_index: extract_market_index(market_index)?,
                swaption_type: swaption_type
                    .map(crate::common::conversion::extract_swaption_type)
                    .transpose()?
                    .unwrap_or(quantsupport::prelude::SwaptionType::Payer),
                day_counter: day_counter
                    .map(extract_day_counter)
                    .transpose()?
                    .unwrap_or(DayCounter::Actual360),
                compounding: compounding
                    .map(extract_compounding)
                    .transpose()?
                    .unwrap_or(Compounding::Simple),
                rate_frequency: rate_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Annual),
                fixed_leg_frequency: fixed_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Annual),
                floating_leg_frequency: floating_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Quarterly),
                calendar: calendar.map(extract_calendar).transpose()?,
            }),
        )
    }
    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
    #[getter]
    fn notional(&self) -> f64 {
        self.notional
    }
    #[getter]
    fn strike(&self) -> f64 {
        self.strike
    }
    #[getter]
    fn swaption_type(&self) -> crate::common::enums::SwaptionType {
        self.swaption_type.into()
    }
    #[getter]
    fn expiry_date(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.expiry_date,
        }
    }
    #[getter]
    fn maturity_date(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.maturity_date,
        }
    }
}

contract_getters! { EuropeanSwaption, this, py;
    currency: crate::common::enums::Currency => this.currency.into();
    market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.market_index.clone() };
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
    compounding: crate::common::enums::Compounding => this.compounding.into();
    rate_frequency: crate::common::enums::Frequency => this.rate_frequency.into();
    fixed_leg_frequency: crate::common::enums::Frequency => this.fixed_leg_frequency.into();
    floating_leg_frequency: crate::common::enums::Frequency => this.floating_leg_frequency.into();
    calendar: Option<crate::time::Calendar> => this.calendar.clone().map(|value| crate::time::Calendar { inner: value.clone() });
}

#[pymethods]
impl EuropeanSwaption {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "expiry_date": self.expiry_date,
                "maturity_date": self.maturity_date,
                "strike": self.strike,
                "notional": self.notional,
                "currency": self.currency,
                "market_index": self.market_index,
                "swaption_type": self.swaption_type,
                "day_counter": self.day_counter,
                "compounding": self.compounding,
                "rate_frequency": self.rate_frequency,
                "fixed_leg_frequency": self.fixed_leg_frequency,
                "floating_leg_frequency": self.floating_leg_frequency,
                "calendar": self.calendar,
            }),
        )
        .map_err(qs_err)
    }
}
