//! An ordered collection of signed positions for a shared pricing context.

use crate::common::{
    conversion::{extract_currency, qs_err},
    enums,
};
use pyo3::{prelude::*, types::PyTuple};
use quantsupport::prelude::{Currency, Portfolio as QsPortfolio};

/// Hold an ordered collection of trades for valuation.
///
/// Use PricingContext.evaluate(portfolio, requests) to value existing
/// positions. The context converts monetary values to its base currency.
/// Cashflows retain their currencies, dates, rate conventions and indices.
/// Compatible coupons use notional weights, with pay and receive legs
/// kept separate. The pricer combines member results in order and leaves
/// incomplete measures absent. Repeated entries count as separate positions.
///
/// Parameters
/// ----------
/// identifier : str
///     Nonempty name used in valuation reports.
/// trades : sequence, optional
///     Positions in evaluation order. Wrap native instruments in Trade.
/// currency : Currency or str, optional
///     Supply the portfolio currency to start without any positions.
#[pyclass(module = "quantsupport", name = "Portfolio", unsendable, subclass)]
pub struct Portfolio {
    inner: QsPortfolio<Py<PyAny>>,
    currency: Option<Currency>,
}

impl Portfolio {
    /// Optional denomination supplied at construction. Valuation still
    /// converts monetary results to the pricing context's base currency.
    pub const fn currency(&self) -> Option<Currency> {
        self.currency
    }

    /// Returns native portfolio membership for dispatch to the portfolio pricer.
    pub const fn native(&self) -> &QsPortfolio<Py<PyAny>> {
        &self.inner
    }
}

#[pymethods]
impl Portfolio {
    #[new]
    #[pyo3(signature=(identifier, trades=None, currency=None))]
    pub fn new(
        identifier: String,
        trades: Option<Vec<Py<PyAny>>>,
        currency: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let currency = currency.map(extract_currency).transpose()?;
        let trades = trades.unwrap_or_default();
        let inner = if trades.is_empty() && currency.is_some() {
            QsPortfolio::empty(identifier)
        } else {
            QsPortfolio::new(identifier, trades)
        }
        .map_err(qs_err)?;
        Ok(Self { inner, currency })
    }

    /// Append a position to the portfolio.
    ///
    /// Parameters
    /// ----------
    /// trade : Trade
    ///     Position to value alongside the existing trades.
    fn add_trade(&mut self, trade: Py<PyAny>) {
        self.inner.add_trade(trade);
    }

    /// Caller-supplied portfolio name carried by aggregate results.
    #[getter]
    fn identifier(&self) -> &str {
        self.inner.identifier()
    }

    /// Optional denomination supplied at construction. Valuation still
    /// converts monetary results to the pricing context's base currency.
    #[getter(currency)]
    fn portfolio_currency(&self) -> Option<enums::Currency> {
        self.currency().map(Into::into)
    }

    /// Ordered tuple of the original positions, including repeated entries.
    /// Adding a trade later leaves previously returned tuples unchanged.
    #[getter]
    fn trades<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.inner.trades())
    }

    fn __len__(&self) -> usize {
        self.inner.trades().len()
    }

    fn __repr__(&self) -> String {
        format!(
            "Portfolio(identifier={:?}, trades={})",
            self.inner.identifier(),
            self.inner.trades().len()
        )
    }
}
