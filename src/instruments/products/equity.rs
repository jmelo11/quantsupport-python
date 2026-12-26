//! Equity forwards and European equity options.

use crate::{
    common::conversion::{
        extract_currency, extract_date, extract_day_counter, extract_market_index,
        extract_option_type, extract_strike, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};
use pyo3::prelude::*;
use quantsupport::prelude::{
    Currency, Date, DayCounter, EquityEuropeanOption as QsEquityEuropeanOption,
    EquityEuropeanOptionTrade, EuroOptionType, MakeInstrument, MarketIndex, Strike,
};

/// Equity forward contract; its position size belongs to `Trade`.
#[pyclass(module = "quantsupport", name = "EquityForward", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct EquityForward {
    identifier: String,
    market_index: MarketIndex,
    delivery_date: Date,
    strike: f64,
    currency: Currency,
    day_counter: DayCounter,
}
impl EquityForward {
    pub fn build_trade(
        &self,
        position: &Trade,
    ) -> PyResult<quantsupport::prelude::EquityForwardTrade> {
        let instrument = quantsupport::prelude::MakeEquityForward::default()
            .with_identifier(self.identifier.clone())
            .with_market_index(self.market_index.clone())
            .with_delivery_date(self.delivery_date)
            .with_strike(self.strike)
            .with_currency(self.currency)
            .with_day_counter(self.day_counter)
            .build()
            .map_err(qs_err)?;
        Ok(quantsupport::prelude::EquityForwardTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(1.0),
            position.side(),
        ))
    }
}
#[pymethods]
impl EquityForward {
    #[new]
    #[pyo3(signature=(identifier, market_index, delivery_date, strike, currency, day_counter=None))]
    fn new(
        identifier: String,
        market_index: &Bound<'_, PyAny>,
        delivery_date: &Bound<'_, PyAny>,
        strike: f64,
        currency: &Bound<'_, PyAny>,
        day_counter: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        if !strike.is_finite() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "strike must be finite",
            ));
        }
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier,
                market_index: extract_market_index(market_index)?,
                delivery_date: extract_date(delivery_date)?,
                strike,
                currency: extract_currency(currency)?,
                day_counter: day_counter
                    .map(extract_day_counter)
                    .transpose()?
                    .unwrap_or(DayCounter::Actual360),
            }),
        )
    }
    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
    #[getter]
    fn strike(&self) -> f64 {
        self.strike
    }
    #[getter]
    fn delivery_date(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.delivery_date,
        }
    }
}

contract_getters! { EquityForward, this, py;
    market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.market_index.clone() };
    currency: crate::common::enums::Currency => this.currency.into();
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
}

#[pymethods]
impl EquityForward {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "market_index": self.market_index,
                "delivery_date": self.delivery_date,
                "strike": self.strike,
                "currency": self.currency,
                "day_counter": self.day_counter,
            }),
        )
        .map_err(qs_err)
    }
}

/// A European equity option.
#[pyclass(module = "quantsupport", name = "EquityOption", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct EquityOption {
    pub identifier: String,
    pub market_index: MarketIndex,
    pub expiry_date: Date,
    pub strike: Strike,
    pub option_type: EuroOptionType,
}

impl EquityOption {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<EquityEuropeanOptionTrade> {
        let instrument = QsEquityEuropeanOption::new(
            self.market_index.clone(),
            self.expiry_date,
            self.strike,
            self.option_type,
            self.identifier.clone(),
        );
        Ok(EquityEuropeanOptionTrade::new(
            instrument,
            position.notional().unwrap_or(1.0),
            position.trade_date()?,
            position.side(),
        ))
    }
}

#[pymethods]
impl EquityOption {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        market_index,
        expiry_date,
        strike,
        option_type,
    ))]
    fn new(
        identifier: String,
        market_index: &Bound<'_, PyAny>,
        expiry_date: &Bound<'_, PyAny>,
        strike: &Bound<'_, PyAny>,
        option_type: &Bound<'_, PyAny>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                market_index: extract_market_index(market_index)?,
                expiry_date: extract_date(expiry_date)?,
                strike: extract_strike(strike)?,
                option_type: extract_option_type(option_type)?,
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { EquityOption, this, py;
    market_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.market_index.clone() };
    expiry_date: crate::time::Date => crate::time::Date { inner: this.expiry_date };
    strike: PyResult<Py<PyAny>> => pythonize::pythonize(py, &this.strike).map(Bound::unbind).map_err(qs_err);
    option_type: crate::common::enums::OptionType => this.option_type.into();
}

#[pymethods]
impl EquityOption {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "market_index": self.market_index,
                "expiry_date": self.expiry_date,
                "strike": self.strike,
                "option_type": self.option_type,
            }),
        )
        .map_err(qs_err)
    }
}
