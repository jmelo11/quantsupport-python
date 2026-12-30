//! The Python `PricingContext` — a context manager wrapping the Rust
//! [`quantsupport::core::pricingcontext::PricingContext`].
//!
//! All market data and configurations are passed as typed objects
//! ([`crate::market::stores`]); the base-curve definition lives in a dedicated
//! [`SingleCurveCSADiscountPolicy`]. Entering the `with` block enables request-driven market construction;
//! leaving it stops the capture and releases all constructed market data.

mod dispatch;
mod script;

use std::{borrow::Cow, collections::HashMap, mem::take, ptr::from_ref};

use pyo3::{
    exceptions::PyValueError,
    pyclass, pymethods,
    types::{PyAnyMethods, PyType},
    Bound, IntoPyObject, Py, PyAny, PyClassInitializer, PyRef, PyResult, Python,
};
use quantsupport::{
    ad::Recording,
    core::{
        collateral, evaluationresults,
        marketdatahandling::{
            constructedelementrequest::ConstructedElementRequest,
            constructedelementstore::ConstructedElementStore,
            marketdata::{MarketData, MarketDataProvider, MarketDataRequest},
        },
        marketsnapshot::MarketSnapshot,
        pricer::Pricer,
        pricingcontext,
        request::Request,
        riskcontext,
    },
    pricers::portfoliopricer::PortfolioPricer,
    quotes::{quote::Level, quoteselector::QuoteSelector, quotestore},
    time::datetime::DateTime as QsDateTime,
    utils::errors::{QSError, Result},
    xva::engine::XVAEngine,
};

use crate::{
    common::{
        conversion::{extract_level, extract_market_index, extract_requests, qs_err},
        enums::{self, Currency, MarketIndex},
        errors::{invalid_value, not_found, state_error},
    },
    instruments::{products::RateFuturesPy, scripting::ScriptedProduct},
    market::{
        forward::ForwardMarketConfiguration,
        scenario::{active_context, enter_context, exit_context, market_view},
        stores::{
            CreditCurveConfiguration, CurveConfiguration, FixingStore, FxStore,
            PricerConfiguration, QuoteStore, SimulationConfiguration, VolatilityCubeConfiguration,
            VolatilitySurfaceConfiguration,
        },
        views::{DiscountCurve, Simulation, VolatilityCube, VolatilitySurface},
    },
    portfolio::Portfolio,
    pricing::{
        collateral::{FixedIncomeDiscountPolicy, SingleCurveCSADiscountPolicy},
        extension::{call_pricer, PricerRegistry, Trade},
        results::EvaluationResults,
        riskcontext::{ContextMarketView, RiskBasis, RiskContext, ZeroRateRisk},
    },
    time::{Date, DateTime},
    xva::{NettingSet, XvaConfig, XvaResult},
};

/// Market inputs and policies used to value trades.
///
/// Set the market inputs through curves, credit_curve_configurations,
/// fixings, quotes, fx, quote_level, csa_policy,
/// fixed_income_policy, volatility_surface_configurations,
/// volatility_cube_configurations, simulation_configurations, and
/// pricer_configurations. Set anchor_fixings to select the historical fixing policy.
/// Reassigning market inputs invalidates constructed data;
/// construction follows subsequent market-data requests.
/// Collection getters return copies; assign the updated collection back.
/// Use ``with context, scenario:`` for temporary ``Scenario`` shocks;
/// the base market remains available when the scenario block exits.
///
/// Parameters
/// ----------
/// quotes : QuoteStore
///     Typed market observations, copied into the context. The store's reference
///     date determines the context evaluation date.
/// curves : sequence of CurveConfiguration
///     Typed quote-based or composite-curve configurations.
///     These are construction inputs, not already constructed DiscountCurve views.
/// fixings : FixingStore, optional
///     Published historical index observations. Defaults to None, retaining the
///     native context's empty fixing store.
/// fx : FxStore, optional
///     Spot exchange rates. Defaults to None, retaining the native empty FX store.
/// volatility_surfaces : sequence of VolatilitySurfaceConfiguration, optional
///     Surface construction inputs. None, the default, configures no surfaces.
/// volatility_cubes : sequence of VolatilityCubeConfiguration, optional
///     Cube construction inputs. None, the default, configures no cubes.
/// pricer_configurations : sequence of PricerConfiguration, optional
///     Instrument pricing models and implementations. None, the default, adds no
///     instrument-specific configurations; pricers requiring one fail at evaluation.
/// simulations : sequence of SimulationConfiguration, optional
///     Simulation construction inputs. None, the default, configures no simulations.
/// csa_policy : SingleCurveCSADiscountPolicy, optional
///     Collateral currency and remuneration curve used for market construction and
///     derivative discounting. None, the default, keeps USD collateral with SOFR
///     remuneration; it does not infer a policy from the supplied curve list.
/// fixed_income_policy : FixedIncomeDiscountPolicy, optional
///     Currency-to-curve discount policy. None, the default, maps the context base
///     currency to its base curve. Straight bonds, notes, and deposits may prefer
///     their instrument discount index; loans use the currency mapping.
/// quote_level : Level or str, optional
///     Calibration quote level: Mid, Bid, or Ask, as an enum or case-insensitive
///     variant name. None, the default, selects Level.Mid.
/// credit_curves : sequence of CreditCurveConfiguration, optional
///     Survival-curve construction inputs. None, the default, configures no credit
///     curves.
/// anchor_fixings : bool, optional
///     True requires historical rates and uses today's publication when
///     present, including zero. Missing today and future resets are forecast.
///     False projects all rates from curves, including past observations.
///
/// Examples
/// --------
///
/// ```python
/// import json
/// from pathlib import Path
///
/// quotes = qs.QuoteStore.from_dict(json.loads(Path("quotes.json").read_text(encoding="utf-8")))
/// curves = qs.CurveConfiguration.from_dict_list(json.loads(Path("curve_specs.json").read_text(encoding="utf-8")))
/// csa_policy = qs.SingleCurveCSADiscountPolicy(collateral_currency="USD", collateral_index="SOFR")
/// trade = qs.Trade(swap, quotes.reference_date)
///
/// with qs.PricingContext(quotes=quotes, curves=curves, csa_policy=csa_policy) as ctx:
///     results = ctx.evaluate(trade, requests=["Value", "Sensitivities"])
/// ```
#[pyclass(
    module = "quantsupport",
    name = "PricingContext",
    unsendable,
    subclass,
    dict
)]
pub struct PricingContext {
    inner: pricingcontext::PricingContext,
    initialized: bool,
    fully_constructed: bool,
    generation: u64,
    python_pricers: PricerRegistry,
    fixed_income_policy: Option<FixedIncomeDiscountPolicy>,
    risk_basis: Option<RiskBasis>,
    risk_context: Option<riskcontext::RiskContext<'static>>,
}

impl PricingContext {
    /// Wrap a dated market snapshot without carrying forward a prior scenario
    /// or risk capture. Curves are constructed on demand after entry.
    pub fn from_snapshot_context(
        inner: pricingcontext::PricingContext,
        fixed_income_policy: Option<FixedIncomeDiscountPolicy>,
    ) -> Self {
        Self {
            inner,
            initialized: false,
            fully_constructed: false,
            generation: 0,
            python_pricers: PricerRegistry::default(),
            fixed_income_policy,
            risk_basis: None,
            risk_context: None,
        }
    }

    /// Process-local identity used to apply a shock only to its active context.
    /// This value has no financial meaning outside the lifetime of the context.
    pub fn key(&self) -> usize {
        from_ref(self) as usize
    }

    /// Version of the active inputs. A scenario from an earlier version
    /// cannot safely supply prices after the market has been replaced.
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Opening date, currency and model assignments before scenario shocks.
    /// Use the active market view to price or request shocked curves.
    pub const fn base_context(&self) -> &pricingcontext::PricingContext {
        &self.inner
    }

    /// Resolve publications, quotes and curves for the current Python scope.
    /// A quote shock also rebuilds a transformed risk basis when necessary.
    ///
    /// # Errors
    /// Requires an active context, compatible scenario inputs and valid curves.
    pub fn market_view(&self) -> PyResult<ContextMarketView<'_>> {
        self.require_initialized()?;
        let base = market_view(self, self.generation, &self.inner)?;
        let mut risk = self.risk_context.as_ref().map(Cow::Borrowed);
        if let Some(basis) = &self.risk_basis {
            let mut quotes = quotestore::QuoteStore::new(self.inner.evaluation_date());
            let mut changed = false;
            for (identifier, original) in self.inner.quote_store().quotes() {
                if let Some(quote) = base.select(identifier) {
                    changed |= quote.levels().mid() != original.levels().mid()
                        || quote.levels().bid() != original.levels().bid()
                        || quote.levels().ask() != original.levels().ask();
                    quotes.add_quote(quote);
                }
            }
            if changed {
                let shocked = self.inner.clone().with_quote_store(quotes);
                risk = Some(Cow::Owned(basis.build(&shocked)?));
            }
        }
        Ok(ContextMarketView::new(base, risk))
    }

    fn require_mutable_market(&self) -> PyResult<()> {
        if self.risk_basis.is_some() {
            return Err(state_error(
                "RiskContext market inputs are read-only; change the original PricingContext and create a new risk view",
            ));
        }
        Ok(())
    }

    fn risk_snapshot(&self, py: Python<'_>, basis: RiskBasis) -> PyResult<Py<RiskContext>> {
        self.require_initialized()?;
        // Input replacement creates an independent request cache. In particular,
        // exiting the derived context must not clear the original context's cache.
        let mut inner = self.inner.clone().with_quote_store(self.quotes()?.into());
        if let Some(timestamp) = self.inner.snapshot_timestamp() {
            inner = inner.with_snapshot_timestamp(timestamp);
        }
        let risk_context = basis.build(&inner)?;
        let snapshot = Self {
            inner,
            initialized: true,
            fully_constructed: false,
            generation: 0,
            python_pricers: self.python_pricers.clone_ref(py),
            fixed_income_policy: self.fixed_income_policy.clone(),
            risk_basis: Some(basis),
            risk_context: Some(risk_context),
        };
        Py::new(
            py,
            PyClassInitializer::from(snapshot).add_subclass(RiskContext),
        )
    }

    fn request_elements(&self, elements: Vec<ConstructedElementRequest>) -> PyResult<MarketData> {
        self.market_view()?
            .handle_request(
                &MarketDataRequest::default().with_constructed_elements_request(elements),
            )
            .map_err(qs_err)
    }

    /// Rebuilds initialized market data after a public input is reassigned.
    fn update_market_inputs(
        &mut self,
        update: impl FnOnce(pricingcontext::PricingContext) -> pricingcontext::PricingContext,
    ) -> PyResult<()> {
        self.require_mutable_market()?;
        let rebuild = self.initialized;
        self.initialized = false;
        self.fully_constructed = false;
        self.generation += 1;
        self.inner = update(take(&mut self.inner))
            .with_constructed_elements(ConstructedElementStore::default());
        if rebuild {
            self.inner.validate().map_err(qs_err)?;
            self.initialized = true;
        }
        Ok(())
    }

    /// Builds the configured fixed-income policy, using the context base curve
    /// when no explicit currency mapping was supplied.
    pub fn build_loan_discount_policy(&self) -> collateral::FixedIncomeDiscountPolicy {
        self.bond_discount_policy(false)
    }

    /// Builds an explicit fixed-income policy or a default backed by the base curve.
    ///
    /// `prefer_instrument_index` affects only the default policy; an explicit
    /// context policy supplies its own preference and currency/index mappings.
    fn bond_discount_policy(
        &self,
        prefer_instrument_index: bool,
    ) -> collateral::FixedIncomeDiscountPolicy {
        self.fixed_income_policy.as_ref().map_or_else(
            || {
                collateral::FixedIncomeDiscountPolicy::new(prefer_instrument_index)
                    .with_discount_curve_index(
                        self.inner.base_currency(),
                        self.inner.base_index().clone(),
                    )
            },
            FixedIncomeDiscountPolicy::build,
        )
    }
    /// Checks that curves and other configured market elements are initialized.
    ///
    /// # Errors
    /// Returns `QuantSupportError` until `initialize()` or context entry succeeds.
    pub fn require_initialized(&self) -> PyResult<()> {
        if self.initialized {
            Ok(())
        } else {
            Err(state_error(
                "PricingContext is not initialized; use it inside a `with` block \
                 or call initialize() first",
            ))
        }
    }
}

#[pymethods]
impl PricingContext {
    #[new]
    #[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
    #[pyo3(signature = (
        quotes,
        curves,
        fixings = None,
        fx = None,
        volatility_surfaces = None,
        volatility_cubes = None,
        pricer_configurations = None,
        simulations = None,
        csa_policy = None,
        fixed_income_policy = None,
        quote_level = None,
        credit_curves = None,
        anchor_fixings = true,
        dividend_curves = None,
    ))]
    fn new(
        quotes: QuoteStore,
        curves: Vec<CurveConfiguration>,
        fixings: Option<FixingStore>,
        fx: Option<FxStore>,
        volatility_surfaces: Option<Vec<VolatilitySurfaceConfiguration>>,
        volatility_cubes: Option<Vec<VolatilityCubeConfiguration>>,
        pricer_configurations: Option<Vec<PricerConfiguration>>,
        simulations: Option<Vec<SimulationConfiguration>>,
        csa_policy: Option<SingleCurveCSADiscountPolicy>,
        fixed_income_policy: Option<FixedIncomeDiscountPolicy>,
        quote_level: Option<&Bound<'_, PyAny>>,
        credit_curves: Option<Vec<CreditCurveConfiguration>>,
        anchor_fixings: bool,
        dividend_curves: Option<Vec<CurveConfiguration>>,
    ) -> PyResult<Self> {
        let mut ctx = pricingcontext::PricingContext::new()
            .with_anchor_fixings(anchor_fixings)
            .with_quote_level(
                quote_level
                    .map(extract_level)
                    .transpose()?
                    .unwrap_or(Level::Mid),
            )
            .with_quote_store(quotes.into())
            .with_curve_configurations(curves.into_iter().map(Into::into).collect());

        if let Some(f) = fixings {
            ctx = ctx.with_fixing_store(f.into());
        }
        if let Some(f) = fx {
            ctx = ctx.with_fx_store(f.into());
        }
        if let Some(v) = volatility_surfaces {
            ctx =
                ctx.with_volatility_surface_configurations(v.into_iter().map(Into::into).collect());
        }
        if let Some(v) = volatility_cubes {
            ctx = ctx.with_volatility_cube_configurations(v.into_iter().map(Into::into).collect());
        }
        if let Some(configurations) = pricer_configurations {
            ctx = ctx
                .with_pricer_configurations(configurations.into_iter().map(Into::into).collect());
        }
        if let Some(s) = simulations {
            ctx = ctx.with_simulation_configurations(s.into_iter().map(Into::into).collect());
        }
        if let Some(d) = csa_policy {
            ctx = ctx.with_csa_policy(&d.build());
        }
        if let Some(configurations) = dividend_curves {
            ctx = ctx.with_dividend_curve_configurations(
                configurations.into_iter().map(Into::into).collect(),
            );
        }
        if let Some(configurations) = credit_curves {
            ctx = ctx.with_credit_curve_configurations(
                configurations.into_iter().map(Into::into).collect(),
            );
        }

        Ok(Self {
            inner: ctx,
            initialized: false,
            fully_constructed: false,
            generation: 0,
            python_pricers: PricerRegistry::default(),
            fixed_income_policy,
            risk_basis: None,
            risk_context: None,
        })
    }

    /// Return the innermost pricing context entered on the current thread.
    /// Enter a context with a ``with`` block before calling this method.
    #[staticmethod]
    fn active(py: Python<'_>) -> PyResult<Py<Self>> {
        active_context(py)
    }

    /// Export the inputs required to reconstruct the current market view.
    ///
    /// The tuple contains the base market snapshot, historical fixings,
    /// quote level, fixing policy and ordered scenario shocks. The snapshot
    /// contains unshocked quotes. Apply the scenario once after restoring
    /// the market to reproduce nested shocks in entry order.
    ///
    /// A selected snapshot retains its observation timestamp. Otherwise the
    /// timestamp defaults to midnight UTC on the quote reference date.
    /// Runtime objects, Python pricers and instrument discount overrides stay
    /// local to this context. A transformed risk basis cannot be exported.
    fn market_inputs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.require_initialized()?;
        if self.risk_basis.is_some() {
            return Err(state_error(
                "A transformed risk basis cannot be exported. Use the original PricingContext.",
            ));
        }
        let view = market_view(self, self.generation, &self.inner)?;
        let timestamp = match self.inner.snapshot_timestamp() {
            Some(timestamp) => timestamp,
            None => QsDateTime::from_date(self.inner.evaluation_date(), 0, 0, 0).map_err(qs_err)?,
        };
        let snapshot = MarketSnapshot::from_context(timestamp, &self.inner).map_err(qs_err)?;
        let inputs = (
            snapshot,
            self.inner.fixing_store(),
            self.inner.quote_level(),
            self.inner.anchor_fixings(),
            view.applied_scenario(),
        );
        pythonize::pythonize(py, &inputs).map_err(qs_err)
    }

    /// Generate a normal independent pricing context at the configured horizon.
    ///
    /// Active source scenarios are included. Enter the returned context or call
    /// initialize() before pricing. Risk is reported against horizon inputs.
    fn advance_to(
        &self,
        py: Python<'_>,
        configuration: &ForwardMarketConfiguration,
    ) -> PyResult<Self> {
        let view = market_view(self, self.generation, &self.inner)?;
        let inner = view.advance_to(configuration.native()).map_err(qs_err)?;
        let mut result = Self::from_snapshot_context(inner, self.fixed_income_policy.clone());
        result.python_pricers = self.python_pricers.clone_ref(py);
        Ok(result)
    }

    /// Origin and assumptions of generated horizon observations, or None.
    #[getter]
    fn market_advancement_details<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(py, &self.inner.market_advancement_details()).map_err(qs_err)
    }

    /// Constructs curves, volatility surfaces/cubes, and simulations.
    ///
    /// Explicitly constructs every configured object. Context entry enables
    /// lazy construction of requested market objects instead.
    fn initialize(&mut self) -> PyResult<()> {
        if !self.fully_constructed {
            self.initialized = false;
            self.inner.initialize().map_err(qs_err)?;
            self.fully_constructed = true;
            self.initialized = true;
        }
        Ok(())
    }

    /// Reference date of the underlying quote store.
    #[getter]
    fn reference_date(&self) -> Date {
        Date::from(self.inner.quote_store().reference_date())
    }

    /// Anchor history and today's published rates. False projects every rate.
    #[getter]
    fn anchor_fixings(&self) -> bool {
        self.inner.anchor_fixings()
    }

    #[setter]
    fn set_anchor_fixings(&mut self, enabled: bool) -> PyResult<()> {
        self.require_mutable_market()?;
        self.inner = self.inner.clone().with_anchor_fixings(enabled);
        self.generation += 1;
        self.fully_constructed = false;
        Ok(())
    }

    /// Alias for `reference_date`, matching the `MarketDataProvider` contract.
    #[getter]
    fn evaluation_date(&self) -> Date {
        Date::from(self.inner.evaluation_date())
    }

    /// Selected observation instant as a DateTime, or None after inputs change.
    #[getter]
    fn snapshot_timestamp(&self) -> Option<DateTime> {
        self.inner.snapshot_timestamp().map(DateTime::from)
    }

    /// Quote level used for construction and calibration; defaults to `Level.Mid`.
    #[getter]
    fn quote_level(&self) -> enums::Level {
        self.inner.quote_level().into()
    }

    /// Snapshot of quote inputs in the active base or scenario market view.
    #[getter]
    fn quotes(&self) -> PyResult<QuoteStore> {
        if !self.initialized {
            return Ok(QuoteStore::from(self.inner.quote_store().clone()));
        }
        let view = self.market_view()?;
        let mut quotes = quotestore::QuoteStore::new(self.inner.evaluation_date());
        for identifier in self.inner.quote_store().quotes().keys() {
            if let Some(quote) = view.select(identifier) {
                quotes.add_quote(quote);
            }
        }
        Ok(QuoteStore::from(quotes))
    }

    /// Historical fixings available to built-in and Python pricers.
    #[getter]
    fn fixings(&self) -> FixingStore {
        FixingStore::from(self.inner.fixing_store().clone())
    }

    /// FX spot store available to built-in and Python pricers.
    #[getter]
    fn fx(&self) -> FxStore {
        FxStore::from(self.inner.fx_store().clone())
    }

    /// Base collateral currency used for curve construction.
    #[getter]
    fn base_currency(&self) -> Currency {
        self.inner.base_currency().into()
    }

    /// Base collateral/remuneration index used by the context.
    #[getter]
    fn base_index(&self) -> MarketIndex {
        MarketIndex::from(self.inner.base_index().clone())
    }

    /// Default collateral policy used for curve construction and derivative valuation.
    #[getter]
    fn csa_policy(&self) -> SingleCurveCSADiscountPolicy {
        collateral::SingleCurveCSADiscountPolicy::new(
            self.inner.base_index().clone(),
            self.inner.base_currency(),
        )
        .into()
    }

    /// Curve construction inputs. Assign a new collection to rebuild the market.
    #[getter]
    fn curves(&self) -> Vec<CurveConfiguration> {
        self.inner
            .curve_configurations()
            .iter()
            .cloned()
            .map(CurveConfiguration::from)
            .collect()
    }

    /// The original credit curve configurations (bootstrap inputs).
    #[getter]
    fn credit_curve_configurations(&self) -> Vec<CreditCurveConfiguration> {
        self.inner
            .credit_curve_configurations()
            .iter()
            .cloned()
            .map(CreditCurveConfiguration::from)
            .collect()
    }

    /// Direct quote-based dividend curve construction inputs.
    #[getter]
    fn dividend_curve_configurations(&self) -> Vec<CurveConfiguration> {
        self.inner
            .dividend_curve_configurations()
            .iter()
            .cloned()
            .map(CurveConfiguration::from)
            .collect()
    }

    #[setter]
    fn set_dividend_curve_configurations(
        &mut self,
        value: Vec<CurveConfiguration>,
    ) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context.with_dividend_curve_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    /// The original volatility surface configurations.
    #[getter]
    fn volatility_surface_configurations(&self) -> Vec<VolatilitySurfaceConfiguration> {
        self.inner
            .volatility_surface_configurations()
            .iter()
            .cloned()
            .map(VolatilitySurfaceConfiguration::from)
            .collect()
    }

    /// The original volatility cube configurations.
    #[getter]
    fn volatility_cube_configurations(&self) -> Vec<VolatilityCubeConfiguration> {
        self.inner
            .volatility_cube_configurations()
            .iter()
            .cloned()
            .map(VolatilityCubeConfiguration::from)
            .collect()
    }

    /// The original simulation configurations.
    #[getter]
    fn simulation_configurations(&self) -> Vec<SimulationConfiguration> {
        self.inner
            .simulation_configurations()
            .iter()
            .cloned()
            .map(SimulationConfiguration::from)
            .collect()
    }

    /// Instrument-level pricer selections and typed model assignments.
    #[getter]
    fn pricer_configurations(&self) -> Vec<PricerConfiguration> {
        self.inner
            .pricer_configurations()
            .iter()
            .cloned()
            .map(PricerConfiguration::from)
            .collect()
    }

    /// Fixed-income discount policy, or None for the context base-curve policy.
    #[getter]
    fn fixed_income_policy(&self) -> Option<FixedIncomeDiscountPolicy> {
        self.fixed_income_policy.clone()
    }

    #[setter]
    fn set_fixed_income_policy(&mut self, policy: Option<FixedIncomeDiscountPolicy>) {
        self.fixed_income_policy = policy;
    }

    #[setter]
    fn set_quote_level(&mut self, level: &Bound<'_, PyAny>) -> PyResult<()> {
        let level = extract_level(level)?;
        self.update_market_inputs(|context| context.with_quote_level(level))
    }

    #[setter]
    fn set_csa_policy(&mut self, policy: SingleCurveCSADiscountPolicy) -> PyResult<()> {
        self.update_market_inputs(|context| context.with_csa_policy(&policy.build()))
    }

    #[setter]
    fn set_quotes(&mut self, value: QuoteStore) -> PyResult<()> {
        self.update_market_inputs(|context| context.with_quote_store(value.into()))
    }

    #[setter]
    fn set_fixings(&mut self, value: FixingStore) -> PyResult<()> {
        self.update_market_inputs(|context| context.with_fixing_store(value.into()))
    }

    #[setter]
    fn set_fx(&mut self, value: FxStore) -> PyResult<()> {
        self.update_market_inputs(|context| context.with_fx_store(value.into()))
    }

    #[setter]
    fn set_curves(&mut self, value: Vec<CurveConfiguration>) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context.with_curve_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    #[setter]
    fn set_credit_curve_configurations(
        &mut self,
        value: Vec<CreditCurveConfiguration>,
    ) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context.with_credit_curve_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    #[setter]
    fn set_volatility_surface_configurations(
        &mut self,
        value: Vec<VolatilitySurfaceConfiguration>,
    ) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context
                .with_volatility_surface_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    #[setter]
    fn set_volatility_cube_configurations(
        &mut self,
        value: Vec<VolatilityCubeConfiguration>,
    ) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context.with_volatility_cube_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    #[setter]
    fn set_simulation_configurations(
        &mut self,
        value: Vec<SimulationConfiguration>,
    ) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context.with_simulation_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    #[setter]
    fn set_pricer_configurations(&mut self, value: Vec<PricerConfiguration>) -> PyResult<()> {
        self.update_market_inputs(|context| {
            context.with_pricer_configurations(value.into_iter().map(Into::into).collect())
        })
    }

    /// Resolves all configured discount curves in the active market view.
    fn discount_curves(&self) -> PyResult<Vec<DiscountCurve>> {
        let requests = self
            .inner
            .curve_configurations()
            .iter()
            .map(|configuration| ConstructedElementRequest::DiscountCurve {
                market_index: configuration.market_index().clone(),
            })
            .collect();
        let market = self.request_elements(requests)?;
        let mut elements: Vec<_> = market
            .constructed_elements()
            .discount_curves()
            .values()
            .cloned()
            .map(DiscountCurve::from)
            .collect();
        elements.sort_by_key(DiscountCurve::index_name);
        Ok(elements)
    }

    /// Resolves one DiscountCurve in the active market view.
    fn curve(&self, index: &Bound<'_, PyAny>) -> PyResult<DiscountCurve> {
        let idx = extract_market_index(index)?;
        let market = self.request_elements(vec![ConstructedElementRequest::DiscountCurve {
            market_index: idx.clone(),
        }])?;
        market
            .constructed_elements()
            .discount_curve(&idx)
            .cloned()
            .map(DiscountCurve::from)
            .ok_or_else(|| not_found(format!("No DiscountCurve for '{idx}'")))
    }

    /// Resolves all configured volatility surfaces in the active market view.
    fn volatility_surfaces(&self) -> PyResult<Vec<VolatilitySurface>> {
        let requests = self
            .inner
            .volatility_surface_configurations()
            .iter()
            .map(
                |configuration| ConstructedElementRequest::VolatilitySurface {
                    market_index: configuration.market_index().clone(),
                },
            )
            .collect();
        let market = self.request_elements(requests)?;
        let mut elements: Vec<_> = market
            .constructed_elements()
            .volatility_surfaces()
            .values()
            .cloned()
            .map(VolatilitySurface::from)
            .collect();
        elements.sort_by_key(VolatilitySurface::index_name);
        Ok(elements)
    }

    /// Resolves one VolatilitySurface in the active market view.
    fn volatility_surface(&self, index: &Bound<'_, PyAny>) -> PyResult<VolatilitySurface> {
        let idx = extract_market_index(index)?;
        let market = self.request_elements(vec![ConstructedElementRequest::VolatilitySurface {
            market_index: idx.clone(),
        }])?;
        market
            .constructed_elements()
            .volatility_surface(&idx)
            .cloned()
            .map(VolatilitySurface::from)
            .ok_or_else(|| not_found(format!("No VolatilitySurface for '{idx}'")))
    }

    /// Resolves all configured volatility cubes in the active market view.
    fn volatility_cubes(&self) -> PyResult<Vec<VolatilityCube>> {
        let requests = self
            .inner
            .volatility_cube_configurations()
            .iter()
            .map(|configuration| ConstructedElementRequest::VolatilityCube {
                market_index: configuration.market_index().clone(),
            })
            .collect();
        let market = self.request_elements(requests)?;
        let mut elements: Vec<_> = market
            .constructed_elements()
            .volatility_cubes()
            .values()
            .cloned()
            .map(VolatilityCube::from)
            .collect();
        elements.sort_by_key(VolatilityCube::index_name);
        Ok(elements)
    }

    /// Resolves one VolatilityCube in the active market view.
    fn volatility_cube(&self, index: &Bound<'_, PyAny>) -> PyResult<VolatilityCube> {
        let idx = extract_market_index(index)?;
        let market = self.request_elements(vec![ConstructedElementRequest::VolatilityCube {
            market_index: idx.clone(),
        }])?;
        market
            .constructed_elements()
            .volatility_cube(&idx)
            .cloned()
            .map(VolatilityCube::from)
            .ok_or_else(|| not_found(format!("No VolatilityCube for '{idx}'")))
    }

    /// Resolves all configured simulations in the active market view.
    fn simulations(&self) -> PyResult<Vec<Simulation>> {
        let requests = self
            .inner
            .simulation_configurations()
            .iter()
            .map(|configuration| ConstructedElementRequest::Simulation {
                market_index: configuration.market_index().clone(),
            })
            .collect();
        let market = self.request_elements(requests)?;
        let mut elements: Vec<_> = market
            .constructed_elements()
            .simulations()
            .values()
            .cloned()
            .map(Simulation::from)
            .collect();
        elements.sort_by_key(Simulation::index_name);
        Ok(elements)
    }

    /// Resolves one Simulation in the active market view.
    fn simulation(&self, index: &Bound<'_, PyAny>) -> PyResult<Simulation> {
        let idx = extract_market_index(index)?;
        let market = self.request_elements(vec![ConstructedElementRequest::Simulation {
            market_index: idx.clone(),
        }])?;
        market
            .constructed_elements()
            .simulations()
            .get(&idx)
            .cloned()
            .map(Simulation::from)
            .ok_or_else(|| not_found(format!("No Simulation for '{idx}'")))
    }

    /// Registers (or replaces) a Python pricer for a Python trade class.
    ///
    /// The most specific exact type is selected first; registered base classes
    /// also handle their subclasses. Python registrations take precedence over
    /// built-in dispatch, which makes built-in trade classes overridable too.
    fn register_pricer(
        &mut self,
        py: Python<'_>,
        trade_type: &Bound<'_, PyType>,
        pricer: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.python_pricers.register(py, trade_type, pricer)
    }

    /// Removes the Python pricer registered for an exact trade class.
    fn unregister_pricer(&mut self, py: Python<'_>, trade_type: &Bound<'_, PyType>) -> bool {
        self.python_pricers.unregister(py, trade_type)
    }

    /// Returns the Python pricer selected for a trade, or `None` when built-in
    /// dispatch will be used.
    fn pricer_for(&self, py: Python<'_>, trade: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>> {
        self.python_pricers.resolve(py, trade)
    }

    fn __enter__(slf: Bound<'_, Self>) -> PyResult<Bound<'_, Self>> {
        {
            let mut context = slf.try_borrow_mut()?;
            context.inner.validate().map_err(qs_err)?;
            context.initialized = true;
        }
        if enter_context(&slf) {
            Recording::start();
        }
        Ok(slf)
    }

    #[pyo3(signature = (_exc_type = None, _exc_value = None, _traceback = None))]
    fn __exit__(
        slf: Bound<'_, Self>,
        _exc_type: Option<&Bound<'_, PyAny>>,
        _exc_value: Option<&Bound<'_, PyAny>>,
        _traceback: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<bool> {
        let (same_context_remains, another_context_remains) = exit_context(&slf)?;
        if !same_context_remains {
            if !another_context_remains {
                Recording::stop();
                Recording::clear();
            }
            let mut context = slf.try_borrow_mut()?;
            *context.inner.constructed_elements_mut() = ConstructedElementStore::default();
            context.initialized = false;
            context.fully_constructed = false;
            context.generation += 1;
        }
        Ok(false)
    }

    /// Evaluates dated payoff code with native LGM models and bootstrapped context curves.
    #[pyo3(signature = (script, n_paths = 1000, seed = 42))]
    fn evaluate_script(
        &self,
        script: &Bound<'_, PyAny>,
        n_paths: usize,
        seed: u64,
    ) -> PyResult<HashMap<String, f64>> {
        self.require_initialized()?;
        if n_paths == 0 {
            return Err(PyValueError::new_err("n_paths must be positive"));
        }
        let script = script
            .extract::<ScriptedProduct>()
            .or_else(|_| ScriptedProduct::from_dict(script))?;
        self.price_script(&script, n_paths, seed)
    }

    /// Evaluates a trade or portfolio through the context's pricing policies.
    ///
    /// `requests` is a list of [`crate::common::enums::Request`] values (or their
    /// string names). Defaults to `[Request.Value]`.
    #[pyo3(signature = (trade, requests = None))]
    pub fn evaluate<'py>(
        slf: PyRef<'py, Self>,
        py: Python<'py>,
        trade: &Bound<'py, PyAny>,
        requests: Option<Vec<Bound<'py, PyAny>>>,
    ) -> PyResult<Py<EvaluationResults>> {
        slf.require_initialized()?;
        let requests = match requests {
            Some(objs) => extract_requests(&objs)?,
            None => vec![Request::Value],
        };

        Self::evaluate_trade(slf, py, trade, &requests)
    }

    /// Creates an owned context snapshot reporting risk against another instrument basket.
    ///
    /// Instrument identifiers define calibration contracts; no target observations
    /// are needed. The basket must span all configured curve risk. Prices retain
    /// the source curves and interpolation. The original context must be initialized.
    /// The returned RiskContext supports evaluate(), portfolios, curve(), and
    /// `with` scopes independently of the original. Market inputs are read-only.
    #[pyo3(signature = (instruments))]
    fn reproject_risk(
        &self,
        py: Python<'_>,
        instruments: Vec<String>,
    ) -> PyResult<Py<RiskContext>> {
        let details = instruments
            .iter()
            .map(|identifier| identifier.parse())
            .collect::<Result<Vec<_>>>()
            .map_err(qs_err)?;
        self.risk_snapshot(py, RiskBasis::Instruments(details))
    }

    /// Creates an owned context snapshot reporting post-bootstrap zero-rate risk.
    ///
    /// Supply ZeroRateRisk grids with explicit conventions and optional dates.
    /// Grids must span the selected curves' native risk, including parent curves.
    /// Prices and interpolation are retained; the original context is unchanged.
    #[pyo3(signature = (grids))]
    fn with_zero_rate_risk(
        &self,
        py: Python<'_>,
        grids: Vec<ZeroRateRisk>,
    ) -> PyResult<Py<RiskContext>> {
        self.risk_snapshot(
            py,
            RiskBasis::ZeroRates(grids.iter().map(ZeroRateRisk::build).collect()),
        )
    }

    /// Simulate exposures, CVA and FVA for the selected netting sets.
    ///
    /// - `config`: an [`XvaConfig`] (models, paths, seed, frequency).
    /// - `netting_sets`: list of [`NettingSet`], each carrying its client's
    ///   [`crate::xva::CsaTerms`] (collateral treatment + credit/funding).
    /// - `include_cs01`: project CVA risk onto par CDS spreads in currency per bp.
    #[allow(clippy::needless_pass_by_value)]
    #[pyo3(signature = (config, netting_sets, include_cs01 = false))]
    fn run_xva(
        &self,
        py: Python<'_>,
        config: XvaConfig,
        netting_sets: Vec<Py<NettingSet>>,
        include_cs01: bool,
    ) -> PyResult<XvaResult> {
        self.require_initialized()?;

        let market = self.market_view()?;
        let mut sets = HashMap::with_capacity(netting_sets.len());
        for netting_set in &netting_sets {
            let netting_set = netting_set.borrow(py);
            if sets.contains_key(netting_set.name()) {
                return Err(invalid_value(format!(
                    "duplicate netting set name '{}'",
                    netting_set.name()
                )));
            }
            sets.insert(netting_set.name().to_string(), netting_set.build(py)?);
        }

        let mut engine =
            XVAEngine::with_market_provider(&self.inner, &market, config.into()).map_err(qs_err)?;
        let (result, cs01) = if include_cs01 {
            engine.run_with_cs01(&mut sets).map_err(qs_err)?
        } else {
            (engine.run(&mut sets).map_err(qs_err)?, Vec::new())
        };
        Ok(XvaResult::from_qs(&result, cs01))
    }
}

impl PricingContext {
    /// Dispatches native pricers and aggregates their completed numeric results.
    /// Native pricers report monetary measures in the context base currency.
    fn evaluate_trade<'py>(
        slf: PyRef<'py, Self>,
        py: Python<'py>,
        trade: &Bound<'py, PyAny>,
        requests: &[Request],
    ) -> PyResult<Py<EvaluationResults>> {
        if let Some(pricer) = slf.python_pricers.resolve(py, trade)? {
            let context = slf.into_pyobject(py)?;
            return call_pricer(py, &pricer, trade, requests, context.as_any());
        }

        if let Ok(portfolio) = trade.extract::<PyRef<'_, Portfolio>>() {
            let context = slf.into_pyobject(py)?;
            let context_ref = context.try_borrow()?;
            let market = context_ref.market_view()?;
            let pricer = PortfolioPricer::new(ContextMemberPricer {
                context: context.clone().unbind(),
            });
            let result = pricer
                .evaluate(portfolio.native(), requests, &market)
                .map_err(qs_err)?;
            return Py::new(py, EvaluationResults::from_qs(&result)?);
        }

        let market = slf.market_view()?;
        let result = slf.evaluate_native_trade(py, trade, requests, &market)?;
        Py::new(py, EvaluationResults::from_qs(&result)?)
    }
}

/// Adapts context trade dispatch to the native portfolio pricer's member interface.
struct ContextMemberPricer {
    context: Py<PricingContext>,
}

impl Pricer for ContextMemberPricer {
    type Item = Py<PyAny>;
    type Policy = ();

    fn evaluate(
        &self,
        trade: &Self::Item,
        requests: &[Request],
        market: &impl MarketDataProvider,
    ) -> Result<evaluationresults::EvaluationResults> {
        Python::attach(|py| {
            let context = self.context.try_borrow(py)?;
            let member = trade.bind(py);
            if let Some(pricer) = context.python_pricers.resolve(py, member)? {
                let context = context.into_pyobject(py)?;
                return call_pricer(py, &pricer, member, requests, context.as_any())
                    .and_then(|result| result.borrow(py).to_qs());
            }
            if member.is_instance_of::<Portfolio>() {
                return PricingContext::evaluate_trade(context, py, member, requests)
                    .and_then(|result| result.borrow(py).to_qs());
            }
            if requests.iter().any(|request| {
                matches!(request, Request::Value | Request::Sensitivities)
            }) {
                if let Ok(position) = member.extract::<PyRef<'_, Trade>>() {
                    if position.instrument_bound(py).is_instance_of::<RateFuturesPy>() {
                        return Err(invalid_value(
                            "Portfolio monetary aggregation requires currency-valued results; rate futures return quotes",
                        ));
                    }
                }
            }
            context.evaluate_native_trade(py, member, requests, market)
        }).map_err(|error| QSError::InvalidValueErr(error.to_string()))
    }

    fn market_data_request(&self, _trade: &Self::Item) -> Option<MarketDataRequest> {
        None
    }
    fn set_discount_policy(&mut self, _policy: Box<()>) {}
    fn discount_policy(&self) -> Option<&()> {
        None
    }
}

impl_class_repr!(PricingContext);

#[cfg(test)]
mod tests {
    use pyo3::PyResult;
    use quantsupport::prelude::{
        DayCounter, Frequency, GaussianRateModelParameters, MarketIndex, ModelConfiguration,
        ParameterSource, Period, PricingContext as NativeContext,
        SimulationConfiguration as NativeSimulation, TimeUnit,
    };

    use crate::market::stores::SimulationConfiguration;

    use super::PricingContext;

    #[test]
    fn replacing_scenarios_preserves_the_previous_snapshot_of_model_inputs() -> PyResult<()> {
        let model = ModelConfiguration::LGM {
            lambda: 0.03,
            parameter_source: ParameterSource::Fixed(GaussianRateModelParameters::new(0.01)),
        };
        let scenarios = NativeSimulation::new(
            MarketIndex::ESTR,
            model,
            256,
            73,
            Period::new(6, TimeUnit::Months),
            Frequency::Monthly,
            DayCounter::Actual365,
        );
        let mut context = PricingContext::from_snapshot_context(NativeContext::new(), None);
        context.set_simulation_configurations(vec![SimulationConfiguration::from(scenarios)])?;
        let original = context.simulation_configurations();
        context.set_simulation_configurations(Vec::new())?;
        assert!(context
            .base_context()
            .simulation_configurations()
            .is_empty());
        assert_eq!(original.len(), 1);
        let restored = NativeSimulation::from(original[0].clone());
        assert_eq!(restored.n_paths(), 256);
        assert_eq!(restored.seed(), 73);
        Ok(())
    }
}
