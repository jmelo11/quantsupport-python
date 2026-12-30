//! Fixed-rate bonds, floating-rate notes and fixed-rate deposits.

use crate::{
    common::conversion::{
        extract_business_day_convention, extract_calendar, extract_compounding, extract_currency,
        extract_date, extract_date_generation_rule, extract_day_counter, extract_frequency,
        extract_market_index, extract_payment_structure, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};
use pyo3::prelude::*;
use quantsupport::prelude::{
    BusinessDayConvention, Calendar, Compounding, ContingentClaim, Currency, Date,
    DateGenerationRule, DayCounter, Discountable, FixedRateBond as QsFixedRateBond,
    FixedRateBondTrade, FixedRateDeposit as QsFixedRateDeposit, FixedRateDepositTrade,
    FloatingRateNote as QsFloatingRateNote, FloatingRateNoteTrade, Frequency, Instrument as _,
    IntoContingentClaims, LegsProvider, MakeFixedRateBond, MakeFixedRateDeposit,
    MakeFloatingRateNote, MakeInstrument, MarketIndex, PaymentStructure, RateDefinition, Recorded,
};

/// A fixed-rate bullet (or amortizing) bond.
#[pyclass(module = "quantsupport", name = "FixedRateBond", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct FixedRateBond {
    identifier: String,
    start_date: Date,
    maturity_date: Date,
    notional: f64,
    rate: f64,
    currency: Currency,
    discount_index: Option<MarketIndex>,
    day_counter: DayCounter,
    compounding: Compounding,
    rate_frequency: Frequency,
    payment_frequency: Frequency,
    payment_structure: PaymentStructure,
    calendar: Option<Calendar>,
    business_day_convention: Option<BusinessDayConvention>,
    date_generation_rule: Option<DateGenerationRule>,
    end_of_month: Option<bool>,
    first_coupon_date: Option<Date>,
    next_to_last_coupon_date: Option<Date>,
}

macro_rules! build_fixed_rate_bond_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        let mut builder = MakeFixedRateBond::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_rate($self.rate)
            .with_notional($position.notional().unwrap_or($self.notional))
            .with_rate_definition(RateDefinition::new(
                $self.day_counter,
                $self.compounding,
                $self.rate_frequency,
            ))
            .with_currency($self.currency)
            .with_payment_frequency($self.payment_frequency)
            .with_payment_structure($self.payment_structure);
        if let Some(index) = &$self.discount_index {
            builder = builder.with_discount_index(index.clone());
        }
        if let Some(calendar) = &$self.calendar {
            builder = builder.with_calendar(calendar.clone());
        }
        if let Some(convention) = $self.business_day_convention {
            builder = builder.with_business_day_convention(convention);
        }
        if let Some(rule) = $self.date_generation_rule {
            builder = builder.with_date_generation_rule(rule);
        }
        if let Some(enabled) = $self.end_of_month {
            builder = builder.with_end_of_month(enabled);
        }
        if let Some(date) = $self.next_to_last_coupon_date {
            builder = builder.with_next_to_last_coupon_date(date);
        }
        if let Some(date) = $self.first_coupon_date {
            builder = builder.with_first_coupon_date(date);
        }
        builder.build().map_err(qs_err)
    }};
}

impl FixedRateBond {
    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(&self, position: &Trade) -> PyResult<FixedRateBondTrade<Recorded>> {
        let instrument: QsFixedRateBond<Recorded> =
            build_fixed_rate_bond_instrument!(self, position, Recorded)?;
        let mut trade = FixedRateBondTrade::new(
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

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: QsFixedRateBond<f64> =
            build_fixed_rate_bond_instrument!(self, position, f64)?;
        FixedRateBondTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
            position.bond_anchor()?,
        )
        .into_contingent_claims(&self.identifier)
        .map_err(qs_err)
    }
}

#[pymethods]
impl FixedRateBond {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        notional,
        rate,
        currency,
        discount_index = None,
        day_counter = None,
        compounding = None,
        rate_frequency = None,
        payment_frequency = None,
        payment_structure = None,
        calendar = None,
        business_day_convention = None,
        date_generation_rule = None,
        end_of_month = None,
        first_coupon_date = None,
        next_to_last_coupon_date = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        rate: f64,
        currency: &Bound<'_, PyAny>,
        discount_index: Option<&Bound<'_, PyAny>>,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        rate_frequency: Option<&Bound<'_, PyAny>>,
        payment_frequency: Option<&Bound<'_, PyAny>>,
        payment_structure: Option<&Bound<'_, PyAny>>,
        calendar: Option<&Bound<'_, PyAny>>,
        business_day_convention: Option<&Bound<'_, PyAny>>,
        date_generation_rule: Option<&Bound<'_, PyAny>>,
        end_of_month: Option<bool>,
        first_coupon_date: Option<&Bound<'_, PyAny>>,
        next_to_last_coupon_date: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                notional,
                rate,
                currency: extract_currency(currency)?,
                discount_index: discount_index.map(extract_market_index).transpose()?,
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
                    .unwrap_or(Frequency::Semiannual),
                payment_frequency: payment_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
                payment_structure: payment_structure
                    .map(extract_payment_structure)
                    .transpose()?
                    .unwrap_or(PaymentStructure::Bullet),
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
            }),
        )
    }

    /// Serializes bond contract terms for constructor round trips.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(py, &serde_json::json!({
            "identifier": self.identifier, "start_date": self.start_date, "maturity_date": self.maturity_date,
            "notional": self.notional, "rate": self.rate, "currency": self.currency, "discount_index": self.discount_index,
            "day_counter": self.day_counter, "compounding": self.compounding,
            "rate_frequency": self.rate_frequency, "payment_frequency": self.payment_frequency,
            "payment_structure": format!("{:?}", crate::common::enums::PaymentStructure::from(self.payment_structure)),
            "calendar": self.calendar, "business_day_convention": self.business_day_convention, "date_generation_rule": self.date_generation_rule,
            "end_of_month": self.end_of_month, "first_coupon_date": self.first_coupon_date, "next_to_last_coupon_date": self.next_to_last_coupon_date
        })).map_err(qs_err)
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { FixedRateBond, this, py;
    start_date: crate::time::Date => crate::time::Date::from(this.start_date);
    maturity_date: crate::time::Date => crate::time::Date::from(this.maturity_date);
    notional: f64 => this.notional;
    rate: f64 => this.rate;
    currency: crate::common::enums::Currency => this.currency.into();
    discount_index: Option<crate::common::enums::MarketIndex> => this.discount_index.clone().map(crate::common::enums::MarketIndex::from);
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
    compounding: crate::common::enums::Compounding => this.compounding.into();
    rate_frequency: crate::common::enums::Frequency => this.rate_frequency.into();
    payment_frequency: crate::common::enums::Frequency => this.payment_frequency.into();
    payment_structure: crate::common::enums::PaymentStructure => this.payment_structure.into();
    calendar: Option<crate::time::Calendar> => this.calendar.clone().map(crate::time::Calendar::from);
    business_day_convention: Option<crate::common::enums::BusinessDayConvention> => this.business_day_convention.map(|value| value.into());
    date_generation_rule: Option<crate::common::enums::DateGenerationRule> => this.date_generation_rule.map(|value| value.into());
    end_of_month: Option<bool> => this.end_of_month;
    first_coupon_date: Option<crate::time::Date> => this.first_coupon_date.map(crate::time::Date::from);
    next_to_last_coupon_date: Option<crate::time::Date> => this.next_to_last_coupon_date.map(crate::time::Date::from);
}

/// A floating-rate note.
#[pyclass(module = "quantsupport", name = "FloatingRateNote", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct FloatingRateNote {
    identifier: String,
    start_date: Date,
    maturity_date: Date,
    notional: f64,
    spread: f64,
    forward_index: MarketIndex,
    currency: Currency,
    payment_frequency: Frequency,
    payment_structure: PaymentStructure,
    calendar: Option<Calendar>,
    business_day_convention: Option<BusinessDayConvention>,
    date_generation_rule: Option<DateGenerationRule>,
    end_of_month: Option<bool>,
    first_coupon_date: Option<Date>,
    next_to_last_coupon_date: Option<Date>,
}

macro_rules! build_frn_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        let mut builder = MakeFloatingRateNote::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_spread($self.spread)
            .with_notional($position.notional().unwrap_or($self.notional))
            .with_forward_index($self.forward_index.clone())
            .with_currency($self.currency)
            .with_side($position.side())
            .with_payment_frequency($self.payment_frequency)
            .with_payment_structure($self.payment_structure);
        if let Some(value) = &$self.calendar {
            builder = builder.with_calendar(value.clone());
        }
        if let Some(value) = $self.business_day_convention {
            builder = builder.with_business_day_convention(value);
        }
        if let Some(value) = $self.date_generation_rule {
            builder = builder.with_date_generation_rule(value);
        }
        if let Some(value) = $self.end_of_month {
            builder = builder.with_end_of_month(value);
        }
        if let Some(value) = $self.first_coupon_date {
            builder = builder.with_first_coupon_date(value);
        }
        if let Some(value) = $self.next_to_last_coupon_date {
            builder = builder.with_next_to_last_coupon_date(value);
        }
        builder.build().map_err(qs_err)
    }};
}

impl FloatingRateNote {
    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(&self, position: &Trade) -> PyResult<FloatingRateNoteTrade<Recorded>> {
        let instrument: QsFloatingRateNote<Recorded> =
            build_frn_instrument!(self, position, Recorded)?;
        Ok(FloatingRateNoteTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
        ))
    }

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: QsFloatingRateNote<f64> = build_frn_instrument!(self, position, f64)?;
        instrument
            .legs()
            .to_vec()
            .into_contingent_claims(&self.identifier)
            .map_err(qs_err)
    }
}

#[pymethods]
impl FloatingRateNote {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        notional,
        spread,
        currency,
        forward_index,
        payment_frequency = None,
        payment_structure = None,
        calendar = None, business_day_convention = None, date_generation_rule = None,
        end_of_month = None, first_coupon_date = None, next_to_last_coupon_date = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        spread: f64,
        currency: &Bound<'_, PyAny>,
        forward_index: &Bound<'_, PyAny>,
        payment_frequency: Option<&Bound<'_, PyAny>>,
        payment_structure: Option<&Bound<'_, PyAny>>,
        calendar: Option<&Bound<'_, PyAny>>,
        business_day_convention: Option<&Bound<'_, PyAny>>,
        date_generation_rule: Option<&Bound<'_, PyAny>>,
        end_of_month: Option<bool>,
        first_coupon_date: Option<&Bound<'_, PyAny>>,
        next_to_last_coupon_date: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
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
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                notional,
                spread,
                forward_index: extract_market_index(forward_index)?,
                currency: extract_currency(currency)?,
                payment_frequency: payment_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Quarterly),
                payment_structure: payment_structure
                    .map(extract_payment_structure)
                    .transpose()?
                    .unwrap_or(PaymentStructure::Bullet),
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { FloatingRateNote, this, py;
    start_date: crate::time::Date => crate::time::Date::from(this.start_date);
    maturity_date: crate::time::Date => crate::time::Date::from(this.maturity_date);
    notional: f64 => this.notional;
    spread: f64 => this.spread;
    forward_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex::from(this.forward_index.clone());
    currency: crate::common::enums::Currency => this.currency.into();
    payment_frequency: crate::common::enums::Frequency => this.payment_frequency.into();
    payment_structure: crate::common::enums::PaymentStructure => this.payment_structure.into();
    calendar: Option<crate::time::Calendar> => this.calendar.clone().map(crate::time::Calendar::from);
    business_day_convention: Option<crate::common::enums::BusinessDayConvention> => this.business_day_convention.map(Into::into);
    date_generation_rule: Option<crate::common::enums::DateGenerationRule> => this.date_generation_rule.map(Into::into);
    end_of_month: Option<bool> => this.end_of_month;
    first_coupon_date: Option<crate::time::Date> => this.first_coupon_date.map(crate::time::Date::from);
    next_to_last_coupon_date: Option<crate::time::Date> => this.next_to_last_coupon_date.map(crate::time::Date::from);

}

#[pymethods]
impl FloatingRateNote {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(py, &serde_json::json!({
            "identifier": self.identifier,
            "start_date": self.start_date,
            "maturity_date": self.maturity_date,
            "notional": self.notional,
            "spread": self.spread,
            "forward_index": self.forward_index,
            "currency": self.currency,
            "payment_frequency": self.payment_frequency,
            "calendar": self.calendar, "business_day_convention": self.business_day_convention,
            "date_generation_rule": self.date_generation_rule, "end_of_month": self.end_of_month,
            "first_coupon_date": self.first_coupon_date, "next_to_last_coupon_date": self.next_to_last_coupon_date,
            "payment_structure": format!("{:?}", crate::common::enums::PaymentStructure::from(self.payment_structure)),
        })).map_err(qs_err)
    }
}

/// A fixed-rate deposit.
#[pyclass(module = "quantsupport", name = "FixedRateDeposit", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct FixedRateDeposit {
    identifier: String,
    start_date: Date,
    maturity_date: Date,
    notional: f64,
    rate: f64,
    currency: Currency,
    discount_index: Option<MarketIndex>,
    day_counter: DayCounter,
    compounding: Compounding,
    rate_frequency: Frequency,
}

macro_rules! build_deposit_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        MakeFixedRateDeposit::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_rate($self.rate)
            .with_notional($position.notional().unwrap_or($self.notional))
            .with_rate_definition(RateDefinition::new(
                $self.day_counter,
                $self.compounding,
                $self.rate_frequency,
            ))
            .with_discount_index($self.discount_index.clone())
            .with_currency($self.currency)
            .with_side($position.side())
            .build()
            .map_err(qs_err)
    }};
}

impl FixedRateDeposit {
    /// Retain the accepted deposit terms without a pricing context or a date roll.
    pub fn from_issued(trade: &FixedRateDepositTrade<f64>) -> PyResult<PyClassInitializer<Self>> {
        use quantsupport::prelude::Trade as _;
        let deposit = trade.instrument();
        let rate = deposit
            .rate()
            .ok_or_else(|| crate::common::errors::invalid_value("Issued deposit has no rate"))?;
        let identifier = deposit.identifier();
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier,
                start_date: deposit.start_date(),
                maturity_date: deposit.maturity_date(),
                notional: trade.notional(),
                rate: rate.rate(),
                currency: deposit.currency(),
                discount_index: deposit.discount_index(),
                day_counter: rate.day_counter(),
                compounding: rate.compounding(),
                rate_frequency: rate.frequency(),
            }),
        )
    }

    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(&self, position: &Trade) -> PyResult<FixedRateDepositTrade<Recorded>> {
        let instrument: QsFixedRateDeposit<Recorded> =
            build_deposit_instrument!(self, position, Recorded)?;
        Ok(FixedRateDepositTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
        ))
    }

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: QsFixedRateDeposit<f64> = build_deposit_instrument!(self, position, f64)?;
        instrument
            .legs()
            .to_vec()
            .into_contingent_claims(&self.identifier)
            .map_err(qs_err)
    }
}

#[pymethods]
impl FixedRateDeposit {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        notional,
        rate,
        currency,
        discount_index = None,
        day_counter = None,
        compounding = None,
        rate_frequency = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        rate: f64,
        currency: &Bound<'_, PyAny>,
        discount_index: Option<&Bound<'_, PyAny>>,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        rate_frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                notional,
                rate,
                currency: extract_currency(currency)?,
                discount_index: discount_index.map(extract_market_index).transpose()?,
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
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { FixedRateDeposit, this, py;
    start_date: crate::time::Date => crate::time::Date::from(this.start_date);
    maturity_date: crate::time::Date => crate::time::Date::from(this.maturity_date);
    notional: f64 => this.notional;
    rate: f64 => this.rate;
    currency: crate::common::enums::Currency => this.currency.into();
    discount_index: Option<crate::common::enums::MarketIndex> => this.discount_index.clone().map(crate::common::enums::MarketIndex::from);
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
    compounding: crate::common::enums::Compounding => this.compounding.into();
    rate_frequency: crate::common::enums::Frequency => this.rate_frequency.into();
}

#[pymethods]
impl FixedRateDeposit {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "start_date": self.start_date,
                "maturity_date": self.maturity_date,
                "notional": self.notional,
                "rate": self.rate,
                "currency": self.currency,
                "discount_index": self.discount_index,
                "day_counter": self.day_counter,
                "compounding": self.compounding,
                "rate_frequency": self.rate_frequency,
            }),
        )
        .map_err(qs_err)
    }
}
