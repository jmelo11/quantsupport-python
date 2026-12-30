//! Python bindings for the quantsupport derivative pricing library.

#[macro_use]
pub mod common;
pub mod instruments;
pub mod market;
pub mod portfolio;
pub mod pricing;
pub mod time;
mod xva;

use pyo3::{
    create_exception,
    exceptions::PyException,
    pymodule,
    types::{PyAnyMethods, PyDictMethods, PyModule, PyModuleMethods, PyType},
    Bound, PyResult,
};

create_exception!(
    quantsupport,
    QuantSupportError,
    PyException,
    "Raised when a quantsupport operation fails."
);

#[pymodule]
fn quantsupport(m: &Bound<'_, PyModule>) -> PyResult<()> {
    register_classes(m)?;
    initialize_errors(m, "quantsupport")
}

/// Register the pricing classes and their instrument makers in an extension.
///
/// A downstream extension can register its own types next, then call
/// [`initialize_errors`] once. Keeping the classes in one native extension
/// gives every instrument and context the same Python type identity.
pub fn register_classes(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // Enums
    m.add_class::<common::enums::Level>()?;
    m.add_class::<common::enums::Interpolator>()?;
    m.add_class::<common::enums::UnitedStatesMarket>()?;
    m.add_class::<common::enums::BrazilMarket>()?;
    m.add_class::<common::enums::AustraliaMarket>()?;
    m.add_class::<common::enums::CanadaMarket>()?;
    m.add_class::<common::enums::NewZealandMarket>()?;
    m.add_class::<common::enums::SouthKoreaMarket>()?;
    m.add_class::<common::enums::ChinaMarket>()?;

    m.add_class::<common::enums::JointCalendarRule>()?;
    m.add_class::<common::enums::Currency>()?;
    m.add_class::<common::enums::MarketIndex>()?;
    m.add_class::<common::enums::Side>()?;
    m.add_class::<common::enums::Compounding>()?;
    m.add_class::<common::enums::Frequency>()?;
    m.add_class::<common::enums::DayCounter>()?;
    m.add_class::<common::enums::TimeUnit>()?;
    m.add_class::<common::enums::BusinessDayConvention>()?;
    m.add_class::<common::enums::DateGenerationRule>()?;
    m.add_class::<common::enums::Request>()?;
    m.add_class::<common::enums::VolatilityType>()?;
    m.add_class::<common::enums::SmileType>()?;
    m.add_class::<common::enums::ScenarioType>()?;
    m.add_class::<common::enums::OptionType>()?;
    m.add_class::<common::enums::CapFloorType>()?;
    m.add_class::<common::enums::CapletFloorletType>()?;
    m.add_class::<common::enums::PaymentStructure>()?;
    // Time
    m.add_class::<time::Date>()?;
    m.add_class::<time::DateTime>()?;
    m.add_class::<time::Period>()?;
    m.add_class::<time::Calendar>()?;
    m.add_class::<time::schedule::Schedule>()?;
    m.add_class::<time::imm::Imm>()?;
    m.add_class::<market::forward::ForwardMarketConfiguration>()?;
    // Market data & configurations
    m.add_class::<market::stores::QuoteStore>()?;
    m.add_class::<market::stores::FixingStore>()?;
    m.add_class::<market::stores::FxStore>()?;
    m.add_class::<market::snapshots::SnapshotSelectionRule>()?;
    m.add_class::<market::snapshots::SnapshotSelector>()?;
    m.add_class::<market::snapshots::MarketSnapshot>()?;
    m.add_class::<market::snapshots::MarketSnapshotStore>()?;
    m.add_class::<market::stores::CurveConfiguration>()?;
    m.add_class::<market::stores::CreditCurveConfiguration>()?;
    m.add_class::<market::stores::VolatilitySurfaceConfiguration>()?;
    m.add_class::<market::stores::VolatilityCubeConfiguration>()?;
    m.add_class::<market::stores::PricerConfiguration>()?;
    m.add_class::<market::stores::SimulationConfiguration>()?;
    m.add_class::<market::scenario::Shock>()?;
    m.add_class::<market::scenario::Scenario>()?;
    m.add_class::<market::curves::ZeroRateTermStructure>()?;
    m.add_class::<market::curves::TenorBasedZeroRateTermStructure>()?;
    // Constructed element views
    m.add_class::<market::views::DiscountCurve>()?;
    m.add_class::<market::views::VolatilitySurface>()?;
    m.add_class::<market::views::VolatilityCube>()?;
    m.add_class::<market::views::Simulation>()?;
    // Context
    m.add_class::<pricing::collateral::SingleCurveCSADiscountPolicy>()?;
    m.add_class::<pricing::collateral::FixedIncomeDiscountPolicy>()?;
    m.add_class::<pricing::bond_anchor::BondPricingAnchorConfig>()?;
    m.add_class::<pricing::context::PricingContext>()?;
    m.add_class::<pricing::riskcontext::RiskContext>()?;
    m.add_class::<pricing::riskcontext::ZeroRateRisk>()?;
    // Python-native extension points
    m.add_class::<pricing::extension::Instrument>()?;
    m.add_class::<pricing::extension::Trade>()?;
    m.add_class::<pricing::extension::Pricer>()?;
    m.add_class::<pricing::extension::MarketDataProvider>()?;
    m.add_class::<pricing::extension::Evaluator>()?;
    m.add_class::<common::enums::SwaptionType>()?;
    m.add_class::<instruments::products::EquityForward>()?;
    m.add_class::<instruments::products::EuropeanSwaption>()?;
    // Instruments
    m.add_class::<instruments::products::Swap>()?;
    m.add_class::<instruments::loan::Loan>()?;
    m.add_class::<instruments::loan_terms::LoanRepaymentStructure>()?;
    m.add_class::<instruments::loan_terms::PrepaymentModelConfiguration>()?;
    m.add_class::<instruments::products::CrossCurrencySwap>()?;
    m.add_class::<instruments::products::BasisSwap>()?;
    m.add_class::<instruments::products::FixFloatCrossCurrencySwap>()?;
    m.add_class::<instruments::products::FixedRateBond>()?;
    m.add_class::<instruments::coupons::InterestRate>()?;
    m.add_class::<instruments::coupons::PayoffOps>()?;
    m.add_class::<instruments::coupons::FixedRateCoupon>()?;
    m.add_class::<instruments::coupons::FloatingRateCoupon>()?;
    m.add_class::<instruments::coupons::OptionEmbeddedCoupon>()?;
    m.add_class::<instruments::products::CallScheduleEntry>()?;
    m.add_class::<instruments::products::SteppedCouponBond>()?;
    m.add_class::<instruments::products::FloatingRateNote>()?;
    m.add_class::<instruments::products::FixedRateDeposit>()?;
    m.add_class::<instruments::products::FxForwardPy>()?;
    m.add_class::<instruments::products::FxOptionPy>()?;
    m.add_class::<instruments::products::EquityOption>()?;
    m.add_class::<instruments::products::CreditDefaultSwapPy>()?;
    m.add_class::<instruments::products::CapFloorPy>()?;
    m.add_class::<instruments::products::CapletFloorletPy>()?;
    m.add_class::<instruments::products::RateFuturesPy>()?;
    m.add_class::<instruments::scripting::ScriptedProduct>()?;
    // Results
    m.add_class::<pricing::results::EvaluationResults>()?;
    m.add_class::<portfolio::Portfolio>()?;
    // XVA
    m.add_class::<xva::XvaConfig>()?;
    m.add_class::<xva::CsaTerms>()?;
    m.add_class::<xva::NettingSet>()?;
    m.add_class::<xva::XvaResult>()?;
    m.add_class::<xva::ExposureProfile>()?;
    instruments::makers::register(m)
}

/// Complete a native extension after adding all product and pricing classes.
///
/// `public_module` is the package from which users import the classes. The
/// module defines the shared exception hierarchy and is used in tracebacks.
/// Call once per extension, before exporting classes to its Python facade.
pub fn initialize_errors(module: &Bound<'_, PyModule>, public_module: &str) -> PyResult<()> {
    if public_module != "quantsupport" {
        for (_, value) in module.dict().iter() {
            if let Ok(class) = value.cast::<PyType>() {
                if class.getattr("__module__")?.eq("quantsupport")? {
                    class.setattr("__module__", public_module)?;
                }
            }
        }
        module
            .py()
            .get_type::<QuantSupportError>()
            .setattr("__module__", public_module)?;
    }
    common::errors::initialize(module)
}

#[cfg(test)]
mod tests {
    use pyo3::{
        sync::PyOnceLock,
        types::{PyAnyMethods, PyDict, PyDictMethods, PyModule},
        PyResult, Python,
    };

    use super::quantsupport;

    fn run_python_contracts(test_cases: &[&str]) -> PyResult<()> {
        // Cargo runs both suites in the same interpreter, possibly on different threads.
        static BINDINGS: PyOnceLock<()> = PyOnceLock::new();
        Python::initialize();
        Python::attach(|py| {
            BINDINGS.get_or_try_init(py, || {
                let module = PyModule::new(py, "quantsupport")?;
                quantsupport(&module)?;
                py.import("sys")?
                    .getattr("modules")?
                    .set_item("quantsupport", module)
            })?;

            // Give unittest the same import root as `python -m unittest discover -s tests`.
            let globals = PyDict::new(py);
            globals.set_item("test_dir", concat!(env!("CARGO_MANIFEST_DIR"), "/tests"))?;
            globals.set_item("test_cases", test_cases)?;
            py.run(
                c"
import sys
import unittest

sys.path.insert(0, test_dir)
try:
    suite = unittest.defaultTestLoader.loadTestsFromNames(test_cases)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    if not result.wasSuccessful():
        raise AssertionError(f'Python contract tests failed for {test_cases}')
finally:
    sys.path.remove(test_dir)
",
                Some(&globals),
                None,
            )
        })
    }

    #[test]
    fn python_zero_curve_contracts() -> PyResult<()> {
        run_python_contracts(&["test_zero_curves.ZeroCurveTests"])
    }

    #[test]
    fn python_dict_and_script_contracts() -> PyResult<()> {
        run_python_contracts(&[
            "test_dict_and_scripting.DictAndScriptTests",
            "test_trade_instrument.TradeInstrumentTests",
        ])
    }
}
