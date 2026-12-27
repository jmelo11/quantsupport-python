//! Deliverable and non-deliverable FX forwards and European FX options.

use pyo3::{pyclass, pymethods, Bound, PyAny, PyClassInitializer, PyResult, Python};
use quantsupport::prelude::{
    Currency, Date, DayCounter, EuroOptionType, FXEuropeanOptionTrade, FXForwardTrade, FXPair,
    MakeFXEuropeanOption, MakeFXForward, MakeInstrument,
};

use crate::{
    common::conversion::{
        extract_currency, extract_date, extract_day_counter, extract_option_type, qs_err,
    },
    pricing::extension::{Instrument, Trade},
};

/// A deliverable or non-deliverable FX forward.
#[pyclass(module = "quantsupport", name = "FxForward", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct FxForwardPy {
    pub identifier: String,
    pub delivery_date: Date,
    pub base_currency: Currency,
    pub quote_currency: Currency,
    pub forward_price: Option<f64>,
    pub forward_points: Option<f64>,
    pub day_counter: Option<DayCounter>,
    pub fixing_date: Option<Date>,
    pub settlement_currency: Option<Currency>,
}

impl FxForwardPy {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<FXForwardTrade> {
        let mut mk = MakeFXForward::default()
            .with_identifier(self.identifier.clone())
            .with_delivery_date(self.delivery_date)
            .with_base_currency(self.base_currency)
            .with_quote_currency(self.quote_currency);
        if let Some(price) = self.forward_price {
            mk = mk.with_forward_price(price);
        }
        if let Some(points) = self.forward_points {
            mk = mk.with_forward_points(points);
        }
        if let Some(dc) = self.day_counter {
            mk = mk.with_day_counter(dc);
        }
        mk = match (self.fixing_date, self.settlement_currency) {
            (Some(fixing), Some(settlement)) => mk.as_ndf(fixing, settlement),
            _ => mk.as_deliverable(),
        };
        let instrument = mk.build().map_err(qs_err)?;
        Ok(FXForwardTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(1.0),
            position.side(),
        ))
    }
}

#[pymethods]
impl FxForwardPy {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        delivery_date,
        base_currency,
        quote_currency,
        forward_price = None,
        forward_points = None,
        day_counter = None,
        fixing_date = None,
        settlement_currency = None,
    ))]
    fn new(
        identifier: String,
        delivery_date: &Bound<'_, PyAny>,
        base_currency: &Bound<'_, PyAny>,
        quote_currency: &Bound<'_, PyAny>,
        forward_price: Option<f64>,
        forward_points: Option<f64>,
        day_counter: Option<&Bound<'_, PyAny>>,
        fixing_date: Option<&Bound<'_, PyAny>>,
        settlement_currency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        if fixing_date.is_some() != settlement_currency.is_some() {
            return Err(crate::common::errors::invalid_value(
                "NDFs require both fixing_date and settlement_currency",
            ));
        }
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                delivery_date: extract_date(delivery_date)?,
                base_currency: extract_currency(base_currency)?,
                quote_currency: extract_currency(quote_currency)?,
                forward_price,
                forward_points,
                day_counter: day_counter.map(extract_day_counter).transpose()?,
                fixing_date: fixing_date.map(extract_date).transpose()?,
                settlement_currency: settlement_currency.map(extract_currency).transpose()?,
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { FxForwardPy, this, py;
    delivery_date: crate::time::Date => crate::time::Date { inner: this.delivery_date };
    base_currency: crate::common::enums::Currency => this.base_currency.into();
    quote_currency: crate::common::enums::Currency => this.quote_currency.into();
    forward_price: Option<f64> => this.forward_price;
    forward_points: Option<f64> => this.forward_points;
    day_counter: Option<crate::common::enums::DayCounter> => this.day_counter.map(|value| value.into());
    fixing_date: Option<crate::time::Date> => this.fixing_date.map(|value| crate::time::Date { inner: value });
    settlement_currency: Option<crate::common::enums::Currency> => this.settlement_currency.map(|value| value.into());
}

#[pymethods]
impl FxForwardPy {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "delivery_date": self.delivery_date,
                "base_currency": self.base_currency,
                "quote_currency": self.quote_currency,
                "forward_price": self.forward_price,
                "forward_points": self.forward_points,
                "day_counter": self.day_counter,
                "fixing_date": self.fixing_date,
                "settlement_currency": self.settlement_currency,
            }),
        )
        .map_err(qs_err)
    }
}

/// A European FX option.
#[pyclass(module = "quantsupport", name = "FxOption", extends = Instrument, from_py_object, subclass, dict, unsendable)]
#[derive(Clone)]
pub struct FxOptionPy {
    pub identifier: String,
    pub expiry_date: Date,
    pub strike: f64,
    pub option_type: EuroOptionType,
    pub base_currency: Currency,
    pub quote_currency: Currency,
}

impl FxOptionPy {
    /// Builds the trade for pricing.
    pub fn build_trade(&self, position: &Trade) -> PyResult<FXEuropeanOptionTrade> {
        let pair = FXPair::new(self.base_currency, self.quote_currency).map_err(qs_err)?;
        let instrument = MakeFXEuropeanOption::default()
            .with_pair(pair)
            .with_identifier(self.identifier.clone())
            .with_expiry_date(self.expiry_date)
            .with_strike(self.strike)
            .with_option_type(self.option_type)
            .with_base_currency(self.base_currency)
            .with_quote_currency(self.quote_currency)
            .build()
            .map_err(qs_err)?;
        Ok(FXEuropeanOptionTrade::new(
            instrument,
            position.trade_date()?,
            position.notional().unwrap_or(1.0),
            position.side(),
        ))
    }
}

#[pymethods]
impl FxOptionPy {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        identifier,
        expiry_date,
        strike,
        option_type,
        base_currency,
        quote_currency,
    ))]
    fn new(
        identifier: String,
        expiry_date: &Bound<'_, PyAny>,
        strike: f64,
        option_type: &Bound<'_, PyAny>,
        base_currency: &Bound<'_, PyAny>,
        quote_currency: &Bound<'_, PyAny>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(
            PyClassInitializer::from(Instrument::new(identifier.clone())).add_subclass(Self {
                identifier: identifier.clone(),
                expiry_date: extract_date(expiry_date)?,
                strike,
                option_type: extract_option_type(option_type)?,
                base_currency: extract_currency(base_currency)?,
                quote_currency: extract_currency(quote_currency)?,
            }),
        )
    }

    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }
}

contract_getters! { FxOptionPy, this, py;
    expiry_date: crate::time::Date => crate::time::Date { inner: this.expiry_date };
    strike: f64 => this.strike;
    option_type: crate::common::enums::OptionType => this.option_type.into();
    base_currency: crate::common::enums::Currency => this.base_currency.into();
    quote_currency: crate::common::enums::Currency => this.quote_currency.into();
}

#[pymethods]
impl FxOptionPy {
    /// Returns JSON-compatible constructor fields.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(
            py,
            &serde_json::json!({
                "identifier": self.identifier,
                "expiry_date": self.expiry_date,
                "strike": self.strike,
                "option_type": self.option_type,
                "base_currency": self.base_currency,
                "quote_currency": self.quote_currency,
            }),
        )
        .map_err(qs_err)
    }
}
