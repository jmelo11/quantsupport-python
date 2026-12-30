//! XVA engine settings, collateral agreements and netting sets.

use pyo3::{
    exceptions::PyTypeError, pyclass, pymethods, types::PyAnyMethods, Bound, Py, PyAny, PyResult,
    Python,
};
use quantsupport::prelude::{
    CSATerms, ContingentClaim, NettingSet as QsNettingSet, XVAEngineConfig,
};

use crate::{
    common::{
        conversion::{extract_currency, extract_market_index, from_py, qs_err},
        enums::{Currency, MarketIndex},
        errors::invalid_value,
    },
    instruments::products::{
        BasisSwap, CrossCurrencySwap, FixFloatCrossCurrencySwap, FixedRateBond, FixedRateDeposit,
        FloatingRateNote, Swap,
    },
    market::curves::{extract_zero_curve, ZeroRateTermStructure},
    pricing::extension::Trade,
};

/// XVA engine configuration (models, paths, seed, frequency).
///
/// Credit, funding and collateral parameters are **not** part of this
/// config — they are per client, see [`CsaTerms`].
#[pyclass(module = "quantsupport", name = "XvaConfig", from_py_object)]
#[derive(Clone)]
pub struct XvaConfig {
    /// Native simulation settings passed to the XVA engine.
    inner: XVAEngineConfig,
}

impl From<XvaConfig> for XVAEngineConfig {
    fn from(value: XvaConfig) -> Self {
        value.inner
    }
}

#[pymethods]
impl XvaConfig {
    /// Builds the configuration from a dict.
    #[staticmethod]
    fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: from_py(obj, "xva config")?,
        })
    }

    fn __repr__(&self) -> String {
        format!(
            "XvaConfig(n_paths={}, seed={}, models={})",
            self.inner.n_paths(),
            self.inner.seed(),
            self.inner.model_configs().len()
        )
    }
}

/// Per-client CSA terms: collateral treatment and credit/funding parameters.
#[pyclass(module = "quantsupport", name = "CsaTerms", from_py_object)]
#[derive(Clone)]
pub struct CsaTerms {
    inner: CSATerms,
}

#[pymethods]
impl CsaTerms {
    #[new]
    #[pyo3(signature = (collateral_index, collateral_currency, credit_spread, recovery, funding_spread = 0.0, credit_index = None, funding_spread_curve = None, funding_index = None, variation_margin = false, counterparty_threshold = 0.0, own_threshold = 0.0, minimum_transfer_amount = 0.0))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        collateral_index: &Bound<'_, PyAny>,
        collateral_currency: &Bound<'_, PyAny>,
        credit_spread: f64,
        recovery: f64,
        funding_spread: f64,
        credit_index: Option<&Bound<'_, PyAny>>,
        funding_spread_curve: Option<&Bound<'_, PyAny>>,
        funding_index: Option<&Bound<'_, PyAny>>,
        variation_margin: bool,
        counterparty_threshold: f64,
        own_threshold: f64,
        minimum_transfer_amount: f64,
    ) -> PyResult<Self> {
        let mut inner = CSATerms::new(
            extract_market_index(collateral_index)?,
            extract_currency(collateral_currency)?,
            credit_spread,
            recovery,
        )
        .with_funding_spread(funding_spread)
        .with_variation_margin(variation_margin)
        .with_margin_amounts(
            counterparty_threshold,
            own_threshold,
            minimum_transfer_amount,
        );
        if let Some(index) = credit_index {
            inner = inner.with_credit_index(extract_market_index(index)?);
        }
        if let Some(curve) = funding_spread_curve {
            inner = inner.with_funding_spread_curve(extract_zero_curve(curve)?);
        }
        if let Some(index) = funding_index {
            inner = inner.with_funding_index(extract_market_index(index)?);
        }
        inner.validate().map_err(qs_err)?;
        Ok(Self { inner })
    }

    /// Builds CSA terms from a dict.
    #[staticmethod]
    fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        let terms = Self {
            inner: from_py(obj, "csa terms")?,
        };
        terms.inner.validate().map_err(qs_err)?;
        Ok(terms)
    }

    #[getter]
    fn variation_margin(&self) -> bool {
        self.inner.variation_margin()
    }

    #[getter]
    fn counterparty_threshold(&self) -> f64 {
        self.inner.counterparty_threshold()
    }

    #[getter]
    fn own_threshold(&self) -> f64 {
        self.inner.own_threshold()
    }

    #[getter]
    fn minimum_transfer_amount(&self) -> f64 {
        self.inner.minimum_transfer_amount()
    }

    #[getter]
    fn collateral_index(&self) -> MarketIndex {
        MarketIndex::from(self.inner.collateral_index().clone())
    }

    #[getter]
    fn collateral_currency(&self) -> Currency {
        self.inner.collateral_currency().into()
    }

    #[getter]
    fn credit_spread(&self) -> f64 {
        self.inner.credit_spread()
    }

    #[getter]
    fn recovery(&self) -> f64 {
        self.inner.recovery()
    }

    #[getter]
    fn funding_spread(&self) -> f64 {
        self.inner.funding_spread()
    }

    /// The reusable zero-rate spread curve, or `None` when absent.
    #[getter]
    fn funding_spread_curve(&self) -> Option<ZeroRateTermStructure> {
        self.inner
            .funding_spread_curve()
            .cloned()
            .map(ZeroRateTermStructure::from)
    }

    #[getter]
    fn funding_index(&self) -> Option<MarketIndex> {
        self.inner.funding_index().cloned().map(MarketIndex::from)
    }

    #[getter]
    fn credit_index(&self) -> Option<MarketIndex> {
        self.inner.credit_index().cloned().map(MarketIndex::from)
    }

    fn __repr__(&self) -> String {
        let funding = if let Some(idx) = self.inner.funding_index() {
            format!("funding_index={idx:?}")
        } else if let Some(c) = self.inner.funding_spread_curve() {
            format!("funding_spread_curve=[{} pillars]", c.dates().len())
        } else {
            format!("funding_spread={}", self.inner.funding_spread())
        };
        format!(
            "CsaTerms(collateral_index={:?}, collateral_currency={}, credit_spread={}, recovery={}, {})",
            self.inner.collateral_index(),
            self.inner.collateral_currency(),
            self.inner.credit_spread(),
            self.inner.recovery(),
            funding,
        )
    }
}

/// A group of trades under a single netting agreement (one client),
/// carrying the client's [`CsaTerms`].
#[pyclass(module = "quantsupport", name = "NettingSet")]
pub struct NettingSet {
    name: String,
    trades: Vec<Py<Trade>>,
    csa: CSATerms,
}

impl NettingSet {
    /// Builds the library netting set (claims + CSA terms).
    pub fn build(&self, py: Python<'_>) -> PyResult<QsNettingSet> {
        let mut claims = Vec::new();
        for position in &self.trades {
            claims.extend(Self::claims(&position.borrow(py), py)?);
        }
        Ok(QsNettingSet::with_csa_terms(claims, self.csa.clone()))
    }

    fn claims(position: &Trade, py: Python<'_>) -> PyResult<Vec<ContingentClaim>> {
        let instrument = position.instrument_bound(py);
        if let Ok(swap) = instrument.extract::<Swap>() {
            swap.claims(position)
        } else if let Ok(xccy) = instrument.extract::<CrossCurrencySwap>() {
            xccy.claims(position)
        } else if let Ok(basis) = instrument.extract::<BasisSwap>() {
            basis.claims(position)
        } else if let Ok(xccy) = instrument.extract::<FixFloatCrossCurrencySwap>() {
            xccy.claims(position)
        } else if let Ok(bond) = instrument.extract::<FixedRateBond>() {
            bond.claims(position)
        } else if let Ok(frn) = instrument.extract::<FloatingRateNote>() {
            frn.claims(position)
        } else if let Ok(deposit) = instrument.extract::<FixedRateDeposit>() {
            deposit.claims(position)
        } else {
            Err(invalid_value("unsupported instrument type in netting set"))
        }
    }
}

#[pymethods]
impl NettingSet {
    #[new]
    fn new(name: String, trades: &Bound<'_, PyAny>, csa: CsaTerms) -> PyResult<Self> {
        let mut specs = Vec::new();
        for item in trades.try_iter()? {
            let item = item?;
            let position = item.extract::<Py<Trade>>().map_err(|_| {
                PyTypeError::new_err("NettingSet requires Trade objects, not bare instruments")
            })?;
            Self::claims(&position.borrow(item.py()), item.py())?;
            specs.push(position);
        }
        Ok(Self {
            name,
            trades: specs,
            csa: csa.inner,
        })
    }

    /// Identifier used to associate the agreement with its exposure and adjustment results.
    #[getter]
    pub fn name(&self) -> &str {
        &self.name
    }

    fn __len__(&self) -> usize {
        self.trades.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "NettingSet(name='{}', trades={})",
            self.name,
            self.trades.len()
        )
    }
}
