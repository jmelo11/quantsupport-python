//! Cross-currency swaps with fixed or floating domestic coupons.

use crate::{
    common::conversion::{
        extract_compounding, extract_currency, extract_date, extract_day_counter,
        extract_frequency, extract_market_index, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};
use pyo3::prelude::*;
use quantsupport::prelude::{
    Compounding, ContingentClaim, Currency, Date, DayCounter,
    FixFloatCrossCurrencySwap as QsFixFloatXccy, FixFloatCrossCurrencySwapTrade,
    FloatFloatCrossCurrencySwap, FloatFloatCrossCurrencySwapTrade, Frequency, IntoContingentClaims,
    LegsProvider, MakeFixFloatCrossCurrencySwap, MakeFloatFloatCrossCurrencySwap, MakeInstrument,
    MarketIndex, RateDefinition, Recorded,
};

/// A float-vs-float cross-currency swap.
#[pyclass(module = "quantsupport", name = "CrossCurrencySwap", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct CrossCurrencySwap {
    pub identifier: String,
    pub start_date: Date,
    pub maturity_date: Date,
    pub domestic_notional: f64,
    pub foreign_notional: f64,
    pub domestic_spread: f64,
    pub foreign_spread: f64,
    pub domestic_currency: Currency,
    pub foreign_currency: Currency,
    pub domestic_market_index: MarketIndex,
    pub foreign_market_index: MarketIndex,
    pub domestic_leg_frequency: Frequency,
    pub foreign_leg_frequency: Frequency,
}

macro_rules! build_xccy_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        MakeFloatFloatCrossCurrencySwap::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_domestic_notional(
                $position
                    .domestic_notional()
                    .unwrap_or($self.domestic_notional),
            )
            .with_foreign_notional(
                $position
                    .foreign_notional()
                    .unwrap_or($self.foreign_notional),
            )
            .with_domestic_spread($self.domestic_spread)
            .with_foreign_spread($self.foreign_spread)
            .with_domestic_currency($self.domestic_currency)
            .with_foreign_currency($self.foreign_currency)
            .with_domestic_market_index($self.domestic_market_index.clone())
            .with_foreign_market_index($self.foreign_market_index.clone())
            .with_side($position.side())
            .with_domestic_leg_frequency($self.domestic_leg_frequency)
            .with_foreign_leg_frequency($self.foreign_leg_frequency)
            .build()
            .map_err(qs_err)
    }};
}

impl CrossCurrencySwap {
    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(
        &self,
        position: &Trade,
    ) -> PyResult<FloatFloatCrossCurrencySwapTrade<Recorded>> {
        let instrument: FloatFloatCrossCurrencySwap<Recorded> =
            build_xccy_instrument!(self, position, Recorded)?;
        Ok(FloatFloatCrossCurrencySwapTrade::new(
            instrument,
            position.trade_date()?,
            position
                .domestic_notional()
                .unwrap_or(self.domestic_notional),
            position.foreign_notional().unwrap_or(self.foreign_notional),
            position.side(),
        ))
    }

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: FloatFloatCrossCurrencySwap<f64> =
            build_xccy_instrument!(self, position, f64)?;
        instrument
            .legs()
            .to_vec()
            .into_contingent_claims(&self.identifier)
            .map_err(qs_err)
    }
}

#[pymethods]
impl CrossCurrencySwap {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        domestic_notional,
        foreign_notional,
        domestic_currency,
        foreign_currency,
        domestic_market_index,
        foreign_market_index,
        domestic_spread = 0.0,
        foreign_spread = 0.0,
        domestic_leg_frequency = None,
        foreign_leg_frequency = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        domestic_notional: f64,
        foreign_notional: f64,
        domestic_currency: &Bound<'_, PyAny>,
        foreign_currency: &Bound<'_, PyAny>,
        domestic_market_index: &Bound<'_, PyAny>,
        foreign_market_index: &Bound<'_, PyAny>,
        domestic_spread: f64,
        foreign_spread: f64,
        domestic_leg_frequency: Option<&Bound<'_, PyAny>>,
        foreign_leg_frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                domestic_notional,
                foreign_notional,
                domestic_spread,
                foreign_spread,
                domestic_currency: extract_currency(domestic_currency)?,
                foreign_currency: extract_currency(foreign_currency)?,
                domestic_market_index: extract_market_index(domestic_market_index)?,
                foreign_market_index: extract_market_index(foreign_market_index)?,
                domestic_leg_frequency: domestic_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
                foreign_leg_frequency: foreign_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }

    #[getter(start_date)]
    fn start_date_py(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.start_date,
        }
    }

    #[getter(maturity_date)]
    fn maturity_date_py(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.maturity_date,
        }
    }

    #[getter(domestic_currency)]
    fn domestic_currency_py(&self) -> crate::common::enums::Currency {
        self.domestic_currency.into()
    }

    #[getter(foreign_currency)]
    fn foreign_currency_py(&self) -> crate::common::enums::Currency {
        self.foreign_currency.into()
    }

    #[getter(domestic_market_index)]
    fn domestic_market_index_py(&self) -> crate::common::enums::MarketIndex {
        crate::common::enums::MarketIndex {
            inner: self.domestic_market_index.clone(),
        }
    }

    #[getter(foreign_market_index)]
    fn foreign_market_index_py(&self) -> crate::common::enums::MarketIndex {
        crate::common::enums::MarketIndex {
            inner: self.foreign_market_index.clone(),
        }
    }
}

contract_getters! { CrossCurrencySwap, this, py;
    domestic_notional: f64 => this.domestic_notional;
    foreign_notional: f64 => this.foreign_notional;
    domestic_spread: f64 => this.domestic_spread;
    foreign_spread: f64 => this.foreign_spread;
    domestic_leg_frequency: crate::common::enums::Frequency => this.domestic_leg_frequency.into();
    foreign_leg_frequency: crate::common::enums::Frequency => this.foreign_leg_frequency.into();
}

#[pymethods]
impl CrossCurrencySwap {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "start_date": self.start_date,
                "maturity_date": self.maturity_date,
                "domestic_notional": self.domestic_notional,
                "foreign_notional": self.foreign_notional,
                "domestic_spread": self.domestic_spread,
                "foreign_spread": self.foreign_spread,
                "domestic_currency": self.domestic_currency,
                "foreign_currency": self.foreign_currency,
                "domestic_market_index": self.domestic_market_index,
                "foreign_market_index": self.foreign_market_index,
                "domestic_leg_frequency": self.domestic_leg_frequency,
                "foreign_leg_frequency": self.foreign_leg_frequency,
            }),
        )
        .map_err(qs_err)
    }
}

/// A fixed-vs-float cross-currency swap.
#[pyclass(module = "quantsupport", name = "FixFloatCrossCurrencySwap", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct FixFloatCrossCurrencySwap {
    pub identifier: String,
    pub start_date: Date,
    pub maturity_date: Date,
    pub domestic_notional: f64,
    pub foreign_notional: f64,
    pub fixed_rate: f64,
    pub spread: Option<f64>,
    pub domestic_currency: Currency,
    pub foreign_currency: Currency,
    pub floating_index: MarketIndex,
    pub day_counter: DayCounter,
    pub compounding: Compounding,
    pub rate_frequency: Frequency,
    pub domestic_leg_frequency: Frequency,
    pub foreign_leg_frequency: Frequency,
}

macro_rules! build_fix_float_xccy_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        let mut mk = MakeFixFloatCrossCurrencySwap::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_domestic_notional(
                $position
                    .domestic_notional()
                    .unwrap_or($self.domestic_notional),
            )
            .with_foreign_notional(
                $position
                    .foreign_notional()
                    .unwrap_or($self.foreign_notional),
            )
            .with_fixed_rate($self.fixed_rate)
            .with_rate_definition(RateDefinition::new(
                $self.day_counter,
                $self.compounding,
                $self.rate_frequency,
            ))
            .with_domestic_currency($self.domestic_currency)
            .with_foreign_currency($self.foreign_currency)
            .with_floating_index($self.floating_index.clone())
            .with_side($position.side())
            .with_domestic_leg_frequency($self.domestic_leg_frequency)
            .with_foreign_leg_frequency($self.foreign_leg_frequency);
        if let Some(spread) = $self.spread {
            mk = mk.with_spread(spread);
        }
        mk.build().map_err(qs_err)
    }};
}

impl FixFloatCrossCurrencySwap {
    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(
        &self,
        position: &Trade,
    ) -> PyResult<FixFloatCrossCurrencySwapTrade<Recorded>> {
        let instrument: QsFixFloatXccy<Recorded> =
            build_fix_float_xccy_instrument!(self, position, Recorded)?;
        Ok(FixFloatCrossCurrencySwapTrade::new(
            instrument,
            position.trade_date()?,
            position
                .domestic_notional()
                .unwrap_or(self.domestic_notional),
            position.foreign_notional().unwrap_or(self.foreign_notional),
            position.side(),
        ))
    }

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: QsFixFloatXccy<f64> =
            build_fix_float_xccy_instrument!(self, position, f64)?;
        instrument
            .legs()
            .to_vec()
            .into_contingent_claims(&self.identifier)
            .map_err(qs_err)
    }
}

#[pymethods]
impl FixFloatCrossCurrencySwap {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        domestic_notional,
        foreign_notional,
        fixed_rate,
        domestic_currency,
        foreign_currency,
        floating_index,
        spread = None,
        day_counter = None,
        compounding = None,
        rate_frequency = None,
        domestic_leg_frequency = None,
        foreign_leg_frequency = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        domestic_notional: f64,
        foreign_notional: f64,
        fixed_rate: f64,
        domestic_currency: &Bound<'_, PyAny>,
        foreign_currency: &Bound<'_, PyAny>,
        floating_index: &Bound<'_, PyAny>,
        spread: Option<f64>,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        rate_frequency: Option<&Bound<'_, PyAny>>,
        domestic_leg_frequency: Option<&Bound<'_, PyAny>>,
        foreign_leg_frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                domestic_notional,
                foreign_notional,
                fixed_rate,
                spread,
                domestic_currency: extract_currency(domestic_currency)?,
                foreign_currency: extract_currency(foreign_currency)?,
                floating_index: extract_market_index(floating_index)?,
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
                domestic_leg_frequency: domestic_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
                foreign_leg_frequency: foreign_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { FixFloatCrossCurrencySwap, this, py;
    start_date: crate::time::Date => crate::time::Date { inner: this.start_date };
    maturity_date: crate::time::Date => crate::time::Date { inner: this.maturity_date };
    domestic_notional: f64 => this.domestic_notional;
    foreign_notional: f64 => this.foreign_notional;
    fixed_rate: f64 => this.fixed_rate;
    spread: Option<f64> => this.spread;
    domestic_currency: crate::common::enums::Currency => this.domestic_currency.into();
    foreign_currency: crate::common::enums::Currency => this.foreign_currency.into();
    floating_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.floating_index.clone() };
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
    compounding: crate::common::enums::Compounding => this.compounding.into();
    rate_frequency: crate::common::enums::Frequency => this.rate_frequency.into();
    domestic_leg_frequency: crate::common::enums::Frequency => this.domestic_leg_frequency.into();
    foreign_leg_frequency: crate::common::enums::Frequency => this.foreign_leg_frequency.into();
}

#[pymethods]
impl FixFloatCrossCurrencySwap {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "start_date": self.start_date,
                "maturity_date": self.maturity_date,
                "domestic_notional": self.domestic_notional,
                "foreign_notional": self.foreign_notional,
                "fixed_rate": self.fixed_rate,
                "spread": self.spread,
                "domestic_currency": self.domestic_currency,
                "foreign_currency": self.foreign_currency,
                "floating_index": self.floating_index,
                "day_counter": self.day_counter,
                "compounding": self.compounding,
                "rate_frequency": self.rate_frequency,
                "domestic_leg_frequency": self.domestic_leg_frequency,
                "foreign_leg_frequency": self.foreign_leg_frequency,
            }),
        )
        .map_err(qs_err)
    }
}
