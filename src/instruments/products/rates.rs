//! Single-currency interest rate swaps, basis swaps and rate futures.

use crate::{
    common::conversion::{
        extract_compounding, extract_currency, extract_date, extract_day_counter,
        extract_frequency, extract_market_index, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};
use pyo3::prelude::*;
use quantsupport::prelude::{
    BasisSwap as QsBasisSwap, BasisSwapTrade, Compounding, ContingentClaim, Currency, Date,
    DayCounter, Frequency, IntoContingentClaims, LegsProvider, MakeBasisSwap, MakeInstrument,
    MakeRateFutures, MakeSwap, MarketIndex, RateDefinition, RateFutures as QsRateFutures,
    RateFuturesTrade, Recorded, Swap as QsSwap, SwapTrade,
};

/// A vanilla fixed-vs-floating interest rate swap.
#[pyclass(module = "quantsupport", name = "Swap", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct Swap {
    pub identifier: String,
    pub start_date: Date,
    pub maturity_date: Date,
    pub notional: f64,
    pub fixed_rate: f64,
    pub spread: Option<f64>,
    pub currency: Currency,
    pub market_index: MarketIndex,
    pub day_counter: DayCounter,
    pub compounding: Compounding,
    pub rate_frequency: Frequency,
    pub fixed_leg_frequency: Frequency,
    pub floating_leg_frequency: Frequency,
}

macro_rules! build_swap_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        let mut mk = MakeSwap::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_fixed_rate($self.fixed_rate)
            .with_notional($position.notional().unwrap_or($self.notional))
            .with_rate_definition(RateDefinition::new(
                $self.day_counter,
                $self.compounding,
                $self.rate_frequency,
            ))
            .with_currency($self.currency)
            .with_market_index($self.market_index.clone())
            .with_side($position.side())
            .with_fixed_leg_frequency($self.fixed_leg_frequency)
            .with_floating_leg_frequency($self.floating_leg_frequency);
        if let Some(spread) = $self.spread {
            mk = mk.with_spread(spread);
        }
        mk.build().map_err(qs_err)
    }};
}

impl Swap {
    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(&self, position: &Trade) -> PyResult<SwapTrade<Recorded>> {
        let instrument: QsSwap<Recorded> = build_swap_instrument!(self, position, Recorded)?;
        Ok(SwapTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
        ))
    }

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: QsSwap<f64> = build_swap_instrument!(self, position, f64)?;
        let trade = SwapTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
        );
        trade.into_contingent_claims().map_err(qs_err)
    }
}

#[pymethods]
impl Swap {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        notional,
        fixed_rate,
        currency,
        market_index,
        spread = None,
        day_counter = None,
        compounding = None,
        rate_frequency = None,
        fixed_leg_frequency = None,
        floating_leg_frequency = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        fixed_rate: f64,
        currency: &Bound<'_, PyAny>,
        market_index: &Bound<'_, PyAny>,
        spread: Option<f64>,
        day_counter: Option<&Bound<'_, PyAny>>,
        compounding: Option<&Bound<'_, PyAny>>,
        rate_frequency: Option<&Bound<'_, PyAny>>,
        fixed_leg_frequency: Option<&Bound<'_, PyAny>>,
        floating_leg_frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                notional,
                fixed_rate,
                spread,
                currency: extract_currency(currency)?,
                market_index: extract_market_index(market_index)?,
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
                fixed_leg_frequency: fixed_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Semiannual),
                floating_leg_frequency: floating_leg_frequency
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

    #[getter(notional)]
    fn notional_py(&self) -> f64 {
        self.notional
    }

    #[getter(fixed_rate)]
    fn fixed_rate_py(&self) -> f64 {
        self.fixed_rate
    }

    #[getter(currency)]
    fn currency_py(&self) -> crate::common::enums::Currency {
        self.currency.into()
    }

    #[getter(market_index)]
    fn market_index_py(&self) -> crate::common::enums::MarketIndex {
        crate::common::enums::MarketIndex {
            inner: self.market_index.clone(),
        }
    }
}

contract_getters! { Swap, this, py;
    spread: Option<f64> => this.spread;
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
    compounding: crate::common::enums::Compounding => this.compounding.into();
    rate_frequency: crate::common::enums::Frequency => this.rate_frequency.into();
    fixed_leg_frequency: crate::common::enums::Frequency => this.fixed_leg_frequency.into();
    floating_leg_frequency: crate::common::enums::Frequency => this.floating_leg_frequency.into();
}

#[pymethods]
impl Swap {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "start_date": self.start_date,
                "maturity_date": self.maturity_date,
                "notional": self.notional,
                "fixed_rate": self.fixed_rate,
                "spread": self.spread,
                "currency": self.currency,
                "market_index": self.market_index,
                "day_counter": self.day_counter,
                "compounding": self.compounding,
                "rate_frequency": self.rate_frequency,
                "fixed_leg_frequency": self.fixed_leg_frequency,
                "floating_leg_frequency": self.floating_leg_frequency,
            }),
        )
        .map_err(qs_err)
    }
}

/// A float-vs-float single-currency basis swap.
#[pyclass(module = "quantsupport", name = "BasisSwap", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct BasisSwap {
    pub identifier: String,
    pub start_date: Date,
    pub maturity_date: Date,
    pub notional: f64,
    pub currency: Currency,
    pub pay_market_index: MarketIndex,
    pub receive_market_index: MarketIndex,
    pub pay_spread: Option<f64>,
    pub receive_spread: Option<f64>,
    pub pay_leg_frequency: Frequency,
    pub receive_leg_frequency: Frequency,
}

macro_rules! build_basis_swap_instrument {
    ($self:expr, $position:expr, $t:ty) => {{
        let mut mk = MakeBasisSwap::<$t>::default()
            .with_identifier($self.identifier.clone())
            .with_start_date($self.start_date)
            .with_maturity_date($self.maturity_date)
            .with_notional($position.notional().unwrap_or($self.notional))
            .with_currency($self.currency)
            .with_pay_market_index($self.pay_market_index.clone())
            .with_receive_market_index($self.receive_market_index.clone())
            .with_side($position.side())
            .with_pay_leg_frequency($self.pay_leg_frequency)
            .with_receive_leg_frequency($self.receive_leg_frequency);
        if let Some(s) = $self.pay_spread {
            mk = mk.with_pay_spread(s);
        }
        if let Some(s) = $self.receive_spread {
            mk = mk.with_receive_spread(s);
        }
        mk.build().map_err(qs_err)
    }};
}

impl BasisSwap {
    /// Builds an AD-enabled trade for pricing.
    pub fn build_trade_dual(&self, position: &Trade) -> PyResult<BasisSwapTrade<Recorded>> {
        let instrument: QsBasisSwap<Recorded> =
            build_basis_swap_instrument!(self, position, Recorded)?;
        Ok(BasisSwapTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(self.notional),
            position.side(),
        ))
    }

    /// Decomposes the trade into contingent claims for XVA.
    pub fn claims(&self, position: &Trade) -> PyResult<Vec<ContingentClaim>> {
        let instrument: QsBasisSwap<f64> = build_basis_swap_instrument!(self, position, f64)?;
        instrument
            .legs()
            .to_vec()
            .into_contingent_claims(&self.identifier)
            .map_err(qs_err)
    }
}

#[pymethods]
impl BasisSwap {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        notional,
        currency,
        pay_market_index,
        receive_market_index,
        pay_spread = None,
        receive_spread = None,
        pay_leg_frequency = None,
        receive_leg_frequency = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        currency: &Bound<'_, PyAny>,
        pay_market_index: &Bound<'_, PyAny>,
        receive_market_index: &Bound<'_, PyAny>,
        pay_spread: Option<f64>,
        receive_spread: Option<f64>,
        pay_leg_frequency: Option<&Bound<'_, PyAny>>,
        receive_leg_frequency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                notional,
                currency: extract_currency(currency)?,
                pay_market_index: extract_market_index(pay_market_index)?,
                receive_market_index: extract_market_index(receive_market_index)?,
                pay_spread,
                receive_spread,
                pay_leg_frequency: pay_leg_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Quarterly),
                receive_leg_frequency: receive_leg_frequency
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

contract_getters! { BasisSwap, this, py;
    start_date: crate::time::Date => crate::time::Date { inner: this.start_date };
    maturity_date: crate::time::Date => crate::time::Date { inner: this.maturity_date };
    notional: f64 => this.notional;
    currency: crate::common::enums::Currency => this.currency.into();
    pay_market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.pay_market_index.clone() };
    receive_market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.receive_market_index.clone() };
    pay_spread: Option<f64> => this.pay_spread;
    receive_spread: Option<f64> => this.receive_spread;
    pay_leg_frequency: crate::common::enums::Frequency => this.pay_leg_frequency.into();
    receive_leg_frequency: crate::common::enums::Frequency => this.receive_leg_frequency.into();
}

#[pymethods]
impl BasisSwap {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "start_date": self.start_date,
                "maturity_date": self.maturity_date,
                "notional": self.notional,
                "currency": self.currency,
                "pay_market_index": self.pay_market_index,
                "receive_market_index": self.receive_market_index,
                "pay_spread": self.pay_spread,
                "receive_spread": self.receive_spread,
                "pay_leg_frequency": self.pay_leg_frequency,
                "receive_leg_frequency": self.receive_leg_frequency,
            }),
        )
        .map_err(qs_err)
    }
}

/// An exchange-traded interest-rate futures position.
#[pyclass(module = "quantsupport", name = "RateFutures", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct RateFuturesPy {
    pub identifier: String,
    pub market_index: MarketIndex,
    pub start_date: Date,
    pub end_date: Date,
    pub futures_price: f64,
    pub contract_size: Option<f64>,
}

impl RateFuturesPy {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<RateFuturesTrade> {
        let mut mk = MakeRateFutures::default()
            .with_identifier(self.identifier.clone())
            .with_market_index(self.market_index.clone())
            .with_start_date(self.start_date)
            .with_end_date(self.end_date)
            .with_futures_price(self.futures_price)
            .with_side(position.side());
        if let Some(size) = self.contract_size {
            mk = mk.with_contract_size(size);
        }
        let instrument: QsRateFutures = mk.build().map_err(qs_err)?;
        Ok(RateFuturesTrade::new(
            instrument,
            position.trade_date()?,
            position.num_contracts(),
            position.side(),
        ))
    }
}

#[pymethods]
impl RateFuturesPy {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        end_date,
        futures_price,
        market_index,
        contract_size = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        end_date: &Bound<'_, PyAny>,
        futures_price: f64,
        market_index: &Bound<'_, PyAny>,
        contract_size: Option<f64>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                market_index: extract_market_index(market_index)?,
                start_date: extract_date(start_date)?,
                end_date: extract_date(end_date)?,
                futures_price,
                contract_size,
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { RateFuturesPy, this, py;
    market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.market_index.clone() };
    start_date: crate::time::Date => crate::time::Date { inner: this.start_date };
    end_date: crate::time::Date => crate::time::Date { inner: this.end_date };
    futures_price: f64 => this.futures_price;
    contract_size: Option<f64> => this.contract_size;
}

#[pymethods]
impl RateFuturesPy {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "market_index": self.market_index,
                "start_date": self.start_date,
                "end_date": self.end_date,
                "futures_price": self.futures_price,
                "contract_size": self.contract_size,
            }),
        )
        .map_err(qs_err)
    }
}
