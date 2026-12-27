//! Single-name credit default swaps.

use pyo3::{pyclass, pymethods, Bound, PyAny, PyClassInitializer, PyResult, Python};
use quantsupport::prelude::{
    CDSTrade, CreditDefaultSwap as QsCreditDefaultSwap, Currency, Date, DayCounter, Frequency,
    MarketIndex,
};

use crate::{
    common::conversion::{
        extract_currency, extract_date, extract_day_counter, extract_frequency,
        extract_market_index, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};

/// A single-name credit default swap.
#[pyclass(module = "quantsupport", name = "CreditDefaultSwap", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct CreditDefaultSwapPy {
    pub identifier: String,
    pub credit_index: MarketIndex,
    pub discount_index: MarketIndex,
    pub currency: Currency,
    pub start_date: Date,
    pub maturity_date: Date,
    pub spread: f64,
    pub recovery: f64,
    pub premium_frequency: Frequency,
    pub day_counter: DayCounter,
}

impl CreditDefaultSwapPy {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<CDSTrade> {
        let instrument = QsCreditDefaultSwap::new(
            self.identifier.clone(),
            self.credit_index.clone(),
            self.discount_index.clone(),
            self.currency,
            self.start_date,
            self.maturity_date,
            self.spread,
            self.recovery,
            self.premium_frequency,
            self.day_counter,
        )
        .map_err(qs_err)?;
        Ok(CDSTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(1.0),
            position.side(),
        ))
    }
}

#[pymethods]
impl CreditDefaultSwapPy {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        start_date,
        maturity_date,
        spread,
        currency,
        credit_index,
        discount_index,
        recovery = 0.4,
        premium_frequency = None,
        day_counter = None,
    ))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        spread: f64,
        currency: &Bound<'_, PyAny>,
        credit_index: &Bound<'_, PyAny>,
        discount_index: &Bound<'_, PyAny>,
        recovery: f64,
        premium_frequency: Option<&Bound<'_, PyAny>>,
        day_counter: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let credit_index = extract_market_index(credit_index)?;
        let credit_index = if matches!(credit_index, MarketIndex::Credit(_)) {
            credit_index
        } else {
            // Allow passing a plain name or non-credit index; coerce to Credit.
            MarketIndex::Credit(credit_index.to_string())
        };
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                credit_index,
                discount_index: extract_market_index(discount_index)?,
                currency: extract_currency(currency)?,
                start_date: extract_date(start_date)?,
                maturity_date: extract_date(maturity_date)?,
                spread,
                recovery,
                premium_frequency: premium_frequency
                    .map(extract_frequency)
                    .transpose()?
                    .unwrap_or(Frequency::Quarterly),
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
}

contract_getters! { CreditDefaultSwapPy, this, py;
    credit_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.credit_index.clone() };
    discount_index: crate::common::enums::MarketIndex => crate::common::enums::MarketIndex { inner: this.discount_index.clone() };
    currency: crate::common::enums::Currency => this.currency.into();
    start_date: crate::time::Date => crate::time::Date { inner: this.start_date };
    maturity_date: crate::time::Date => crate::time::Date { inner: this.maturity_date };
    spread: f64 => this.spread;
    recovery: f64 => this.recovery;
    premium_frequency: crate::common::enums::Frequency => this.premium_frequency.into();
    day_counter: crate::common::enums::DayCounter => this.day_counter.into();
}

#[pymethods]
impl CreditDefaultSwapPy {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "credit_index": self.credit_index,
                "discount_index": self.discount_index,
                "currency": self.currency,
                "start_date": self.start_date,
                "maturity_date": self.maturity_date,
                "spread": self.spread,
                "recovery": self.recovery,
                "premium_frequency": self.premium_frequency,
                "day_counter": self.day_counter,
            }),
        )
        .map_err(qs_err)
    }
}
