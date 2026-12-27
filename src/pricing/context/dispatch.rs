//! Map a Python position to its native pricer, preserving the active market view.

use pyo3::{
    types::{PyAnyMethods, PyTypeMethods},
    Bound, PyAny, PyRef, PyResult, Python,
};
use quantsupport::{
    prelude::{
        BackwardFourierEvolutionBondPricer, BlackEuropeanOptionPricer, BlackMCEuropeanOptionPricer,
        BondPricer, CDSPricer, ClosedFormBlackCapPricer, ClosedFormBlackCapletPricer,
        ClosedFormHullWhiteSwaptionPricer, DiscountPolicy, DiscountedCashflowPricer,
        EquityForwardPricer, EvaluationResults, FXEuropeanOptionPricer, FXForwardPricer,
        InstrumentType, LoanPricer, MarketDataProvider, MarketIndex, ModelConfiguration,
        ParameterSource, Pricer, PricerImplementation, QSError, RateFuturesPricer, Recording,
        Request, TreeBasedBondPricer,
    },
    pricers::rates::{
        closedformhullwhitecapletpricer::ClosedFormHullWhiteCapletPricer,
        closedformhullwhitecappricer::ClosedFormHullWhiteCapPricer,
    },
};

use super::PricingContext;
use crate::{
    common::{conversion::qs_err, errors::invalid_value},
    instruments::{
        loan::Loan,
        products::{
            BasisSwap, CapFloorPy, CapletFloorletPy, CreditDefaultSwapPy, CrossCurrencySwap,
            EquityForward, EquityOption, EuropeanSwaption, FixFloatCrossCurrencySwap,
            FixedRateBond, FixedRateDeposit, FloatingRateNote, FxForwardPy, FxOptionPy,
            RateFuturesPy, SteppedCouponBond, Swap,
        },
    },
    pricing::extension::Trade,
};

impl PricingContext {
    /// Keep native results numeric until the Python API boundary.
    pub(super) fn evaluate_native_trade<'py>(
        &self,
        py: Python<'py>,
        trade: &Bound<'py, PyAny>,
        requests: &[Request],
        market: &impl MarketDataProvider,
    ) -> PyResult<EvaluationResults> {
        // Keep fixed contract terms off the AD tape. Each native pricer starts
        // a fresh recording for its market inputs.
        Recording::stop();
        let position = trade.extract::<PyRef<'_, Trade>>().map_err(|_| {
            pyo3::exceptions::PyTypeError::new_err(
                "native pricing requires Trade(instrument, trade_date, side), not a bare instrument"
            )
        })?;
        NativePricing {
            context: self,
            requests,
            market,
        }
        .evaluate(&position, position.instrument_bound(py))
    }
}

/// A single valuation, shared by standalone trades and portfolio members.
struct NativePricing<'a, Market> {
    context: &'a PricingContext,
    requests: &'a [Request],
    market: &'a Market,
}

impl<Market: MarketDataProvider> NativePricing<'_, Market> {
    fn evaluate(
        &self,
        position: &Trade,
        instrument: &Bound<'_, PyAny>,
    ) -> PyResult<EvaluationResults> {
        if let Some(result) = self.cashflow_products(position, instrument)? {
            return Ok(result);
        }
        if let Ok(forward) = instrument.extract::<PyRef<'_, FxForwardPy>>() {
            return self.price_with_csa(FXForwardPricer::new(), &forward.build_trade(position)?);
        }
        if let Ok(option) = instrument.extract::<PyRef<'_, FxOptionPy>>() {
            return self.fx_option(position, &option);
        }
        if let Ok(forward) = instrument.extract::<PyRef<'_, EquityForward>>() {
            return self
                .price_with_csa(EquityForwardPricer::new(), &forward.build_trade(position)?);
        }
        if let Ok(option) = instrument.extract::<PyRef<'_, EquityOption>>() {
            return self.equity_option(position, &option);
        }
        if let Ok(cds) = instrument.extract::<PyRef<'_, CreditDefaultSwapPy>>() {
            return self.price_with_csa(CDSPricer::new(), &cds.build_trade(position)?);
        }
        if let Ok(swaption) = instrument.extract::<PyRef<'_, EuropeanSwaption>>() {
            return self.swaption(position, &swaption);
        }
        if let Ok(cap) = instrument.extract::<PyRef<'_, CapFloorPy>>() {
            return self.rate_option(
                InstrumentType::CapFloor,
                &cap.market_index,
                &cap.build_trade(position)?,
                ClosedFormBlackCapPricer::new,
                ClosedFormHullWhiteCapPricer::new,
            );
        }
        if let Ok(optionlet) = instrument.extract::<PyRef<'_, CapletFloorletPy>>() {
            return self.rate_option(
                InstrumentType::CapletFloorlet,
                &optionlet.market_index,
                &optionlet.build_trade(position)?,
                ClosedFormBlackCapletPricer::new,
                ClosedFormHullWhiteCapletPricer::new,
            );
        }
        if let Ok(futures) = instrument.extract::<PyRef<'_, RateFuturesPy>>() {
            return RateFuturesPricer::new()
                .evaluate(&futures.build_trade(position)?, self.requests, self.market)
                .map_err(qs_err);
        }
        Err(invalid_value(format!(
            "no native pricer for instrument type '{}'; \
             call context.register_pricer(TradeType, pricer)",
            instrument.get_type().name()?
        )))
    }

    /// Swaps use the CSA discount policy. Bonds, notes, deposits and loans
    /// use the fixed-income policy, which may honor the contract's own index.
    fn cashflow_products(
        &self,
        position: &Trade,
        instrument: &Bound<'_, PyAny>,
    ) -> PyResult<Option<EvaluationResults>> {
        let result = if let Ok(loan) = instrument.extract::<PyRef<'_, Loan>>() {
            self.loan(position, &loan)
        } else if let Ok(swap) = instrument.extract::<PyRef<'_, Swap>>() {
            self.price_with_csa(
                DiscountedCashflowPricer::new(),
                &swap.build_trade_dual(position)?,
            )
        } else if let Ok(swap) = instrument.extract::<PyRef<'_, CrossCurrencySwap>>() {
            self.price_with_csa(
                DiscountedCashflowPricer::new(),
                &swap.build_trade_dual(position)?,
            )
        } else if let Ok(swap) = instrument.extract::<PyRef<'_, BasisSwap>>() {
            self.price_with_csa(
                DiscountedCashflowPricer::new(),
                &swap.build_trade_dual(position)?,
            )
        } else if let Ok(swap) = instrument.extract::<PyRef<'_, FixFloatCrossCurrencySwap>>() {
            self.price_with_csa(
                DiscountedCashflowPricer::new(),
                &swap.build_trade_dual(position)?,
            )
        } else if let Ok(bond) = instrument.extract::<PyRef<'_, FixedRateBond>>() {
            self.price_with_policy(
                BondPricer::new(),
                &bond.build_trade_dual(position)?,
                self.context.bond_discount_policy(true),
            )
        } else if let Ok(bond) = instrument.extract::<PyRef<'_, SteppedCouponBond>>() {
            self.stepped_bond(position, &bond)
        } else if let Ok(note) = instrument.extract::<PyRef<'_, FloatingRateNote>>() {
            self.price_with_policy(
                DiscountedCashflowPricer::new(),
                &note.build_trade_dual(position)?,
                self.context.bond_discount_policy(true),
            )
        } else if let Ok(deposit) = instrument.extract::<PyRef<'_, FixedRateDeposit>>() {
            self.price_with_policy(
                DiscountedCashflowPricer::new(),
                &deposit.build_trade_dual(position)?,
                self.context.bond_discount_policy(true),
            )
        } else {
            return Ok(None);
        };
        result.map(Some)
    }

    fn price_with_policy<P: Pricer<Policy = dyn DiscountPolicy>>(
        &self,
        mut pricer: P,
        trade: &P::Item,
        policy: impl DiscountPolicy + 'static,
    ) -> PyResult<EvaluationResults> {
        pricer.set_discount_policy(Box::new(policy));
        pricer
            .evaluate(trade, self.requests, self.market)
            .map_err(qs_err)
    }

    fn price_with_csa<P: Pricer<Policy = dyn DiscountPolicy>>(
        &self,
        pricer: P,
        trade: &P::Item,
    ) -> PyResult<EvaluationResults> {
        self.price_with_policy(pricer, trade, self.context.inner.csa_policy())
    }

    fn loan(&self, position: &Trade, loan: &Loan) -> PyResult<EvaluationResults> {
        let trade = loan.build_native_loan_trade(position)?;
        let pricer = self
            .context
            .inner
            .pricer_configuration(InstrumentType::Loan)
            .map_or_else(|| Ok(LoanPricer::default()), LoanPricer::from_configuration)
            .map_err(qs_err)?;
        self.price_with_policy(pricer, &trade, self.context.build_loan_discount_policy())
    }

    fn stepped_bond(
        &self,
        position: &Trade,
        bond: &SteppedCouponBond,
    ) -> PyResult<EvaluationResults> {
        let trade = bond.build_trade_dual(position)?;
        let policy = self.context.bond_discount_policy(false);
        match self
            .context
            .inner
            .pricer_configuration(InstrumentType::SteppedCouponBond)
            .map(|configuration| configuration.pricer())
        {
            Some(PricerImplementation::BackwardFourierEvolution { .. }) => {
                self.price_with_policy(BackwardFourierEvolutionBondPricer::new(), &trade, policy)
            }
            Some(PricerImplementation::TreeBased { .. }) => {
                self.price_with_policy(TreeBasedBondPricer::new(), &trade, policy)
            }
            Some(other) => Err(invalid_value(format!(
                "Configured pricer {other:?} cannot price a stepped-coupon bond"
            ))),
            None => Err(qs_err(QSError::NotFoundErr(
                "SteppedCouponBond requires a pricer configuration".into(),
            ))),
        }
    }

    fn fx_option(&self, position: &Trade, option: &FxOptionPy) -> PyResult<EvaluationResults> {
        if let Some(configuration) = self
            .context
            .inner
            .pricer_configuration(InstrumentType::FXEuropeanOption)
        {
            if !matches!(
                configuration.pricer(),
                PricerImplementation::BlackClosedForm
            ) {
                return Err(invalid_value(format!(
                    "FxEuropeanOption requires BlackClosedForm, got {:?}",
                    configuration.pricer()
                )));
            }
        }
        self.price_with_csa(
            FXEuropeanOptionPricer::new(),
            &option.build_trade(position)?,
        )
    }

    /// The Monte Carlo pricer reads the simulated observations at the exact expiry.
    fn equity_option(
        &self,
        position: &Trade,
        option: &EquityOption,
    ) -> PyResult<EvaluationResults> {
        let trade = option.build_trade(position)?;
        let implementation = self
            .context
            .inner
            .pricer_configuration(InstrumentType::EquityEuropeanOption)
            .map(|configuration| configuration.pricer());
        match implementation {
            None | Some(PricerImplementation::BlackClosedForm) => {
                self.price_with_csa(BlackEuropeanOptionPricer::new(), &trade)
            }
            Some(PricerImplementation::BlackMonteCarlo) => {
                self.price_with_csa(BlackMCEuropeanOptionPricer::new(), &trade)
            }
            Some(other) => Err(invalid_value(format!(
                "EquityEuropeanOption requires BlackClosedForm or BlackMonteCarlo, got {other:?}"
            ))),
        }
    }

    fn swaption(
        &self,
        position: &Trade,
        swaption: &EuropeanSwaption,
    ) -> PyResult<EvaluationResults> {
        let configuration = self
            .context
            .inner
            .pricer_configuration(InstrumentType::EuropeanSwaption)
            .ok_or_else(|| invalid_value("EuropeanSwaption requires a pricer configuration"))?;
        let pricer = ClosedFormHullWhiteSwaptionPricer::from_configuration(
            configuration,
            &swaption.market_index,
        )
        .map_err(qs_err)?;
        self.price_with_csa(pricer, &swaption.build_trade_dual(position)?)
    }

    /// Caps and individual optionlets can use different models for the same index.
    fn rate_option<Black, HullWhite>(
        &self,
        family: InstrumentType,
        index: &MarketIndex,
        trade: &Black::Item,
        black: fn() -> Black,
        hull_white: fn(f64, f64) -> HullWhite,
    ) -> PyResult<EvaluationResults>
    where
        Black: Pricer<Policy = dyn DiscountPolicy>,
        HullWhite: Pricer<Item = Black::Item, Policy = dyn DiscountPolicy>,
    {
        let Some(configuration) = self.context.inner.pricer_configuration(family) else {
            return self.price_with_csa(black(), trade);
        };
        match configuration.pricer() {
            PricerImplementation::BlackClosedForm => self.price_with_csa(black(), trade),
            PricerImplementation::HullWhiteClosedForm => {
                let Some(ModelConfiguration::HullWhite {
                    alpha,
                    parameter_source: ParameterSource::Fixed(parameters),
                }) = configuration.model(index)
                else {
                    return Err(invalid_value(format!(
                        "{family:?} requires a HullWhite model with fixed sigma for {index}"
                    )));
                };
                self.price_with_csa(hull_white(*alpha, parameters.sigma()), trade)
            }
            other => Err(invalid_value(format!(
                "{family:?} requires BlackClosedForm or HullWhiteClosedForm, got {other:?}"
            ))),
        }
    }
}
