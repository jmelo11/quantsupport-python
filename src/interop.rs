//! Portable numerical inputs for separately compiled extensions.
//!
//! PyO3 classes and recording tapes belong to this extension alone. Exchange
//! ordinary Python values through serde at registration, then let each engine
//! run on owned native data. A returned position is constructed here so it can
//! be valued directly by the original Python pricing context.

use pyo3::{prelude::*, types::PyDict};
use quantsupport::prelude::{
    Compounding, DayCounter, FixedRateBondTrade, FixedRateDepositTrade, Frequency, LoanTrade,
    MakeFixedRateDeposit, MakeLoan, RateDefinition, SwapTrade, Trade as _,
};
use serde::Serialize;

use crate::{
    common::{
        conversion::{
            dataframe_from_dict, datetime_column, extract_compounding, extract_currency,
            extract_date, extract_day_counter, extract_frequency, extract_market_index,
            extract_period, qs_err,
        },
        errors::{guard_extension, invalid_type, invalid_value},
    },
    instruments::{
        coupons::extract_coupons,
        loan::{Loan, LoanSchedule},
        loan_terms::{LoanRepaymentStructure, PrepaymentModelConfiguration},
        makers::MakeInstrument,
        products::{FixedRateBond, FixedRateDeposit, Swap},
    },
    pricing::extension::Trade,
};

/// Inputs are versioned together with the Python package and Rust dependency.
#[pymodule(name = "_interop")]
pub fn native_inputs(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(trade_inputs, module)?)?;
    module.add_function(wrap_pyfunction!(signed_loan, module)?)?;
    module.add_function(wrap_pyfunction!(signed_deposit, module)?)?;
    module.add_function(wrap_pyfunction!(datetime_column, module)?)?;
    module.add_function(wrap_pyfunction!(dataframe_from_dict, module)?)?;
    module.add_function(wrap_pyfunction!(maker_inputs, module)?)?;
    module.add_function(wrap_pyfunction!(guard_extension, module)?)?;
    // Use the ordinary constructor conversions, including enum aliases, dates
    // and tagged user-defined market indices.
    macro_rules! converter {
        ($name:ident, $extract:path) => {{
            #[pyfunction]
            fn $name<'py>(value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
                pythonize::pythonize(value.py(), &$extract(value)?).map_err(qs_err)
            }
            module.add_function(wrap_pyfunction!($name, module)?)?;
        }};
    }
    converter!(currency, extract_currency);
    converter!(market_index, extract_market_index);
    converter!(day_counter, extract_day_counter);
    converter!(frequency, extract_frequency);
    converter!(date, extract_date);
    Ok(())
}

fn tagged_input<'py>(
    py: Python<'py>,
    kind: &str,
    value: &impl Serialize,
) -> PyResult<Bound<'py, PyAny>> {
    let inputs = PyDict::new(py);
    inputs.set_item(kind, pythonize::pythonize(py, value).map_err(qs_err)?)?;
    Ok(inputs.into_any())
}

/// Export the signed position, preserving the resolved leg and overrides.
#[pyfunction]
fn trade_inputs<'py>(py: Python<'py>, trade: &Trade) -> PyResult<Bound<'py, PyAny>> {
    let product = trade.instrument_bound(py);
    if product.is_instance_of::<Loan>() {
        let loan = product.extract::<PyRef<'_, Loan>>()?;
        return tagged_input(py, "Loan", &loan.build_numeric_trade(trade)?);
    }
    if product.is_instance_of::<Swap>() {
        let swap = product.extract::<PyRef<'_, Swap>>()?;
        return tagged_input(
            py,
            "Swap",
            &SwapTrade::<f64>::from(swap.build_trade_dual(trade)?),
        );
    }
    if product.is_instance_of::<FixedRateDeposit>() {
        let deposit = product.extract::<PyRef<'_, FixedRateDeposit>>()?;
        return tagged_input(
            py,
            "FixedRateDeposit",
            &FixedRateDepositTrade::<f64>::from(deposit.build_trade_dual(trade)?),
        );
    }
    if product.is_instance_of::<FixedRateBond>() {
        let bond = product.extract::<PyRef<'_, FixedRateBond>>()?;
        return tagged_input(
            py,
            "FixedRateBond",
            &FixedRateBondTrade::<f64>::from(bond.build_trade_dual(trade)?),
        );
    }
    Err(invalid_type(
        product,
        "Loan, FixedRateDeposit, FixedRateBond or Swap",
        Some("trade.instrument"),
    ))
}

/// Keep both the issued cash flows and the conventions used to generate them.
#[pyfunction]
fn signed_loan(
    py: Python<'_>,
    position: &Bound<'_, PyAny>,
    schedule: &Bound<'_, PyAny>,
) -> PyResult<Trade> {
    let trade: LoanTrade<f64> = pythonize::depythonize(position).map_err(qs_err)?;
    let schedule = pythonize::depythonize(schedule).map_err(qs_err)?;
    let loan = Loan::from_issued(trade.instrument(), schedule)?;
    Ok(Trade::signed(
        Py::<Loan>::new(py, loan)?.into_any(),
        trade.trade_date(),
        trade.side(),
        Some(trade.instrument().notional()),
    ))
}

/// Retain the issue rate and signed principal of a resolved deposit.
#[pyfunction]
fn signed_deposit(py: Python<'_>, position: &Bound<'_, PyAny>) -> PyResult<Trade> {
    let trade: FixedRateDepositTrade<f64> = pythonize::depythonize(position).map_err(qs_err)?;
    let deposit = FixedRateDeposit::from_issued(&trade)?;
    Ok(Trade::signed(
        Py::<FixedRateDeposit>::new(py, deposit)?.into_any(),
        trade.trade_date(),
        trade.side(),
        Some(trade.notional()),
    ))
}

/// Remove a recognized maker field, leaving unknown arguments for validation.
fn take_parameter<'py>(
    fields: &Bound<'py, PyDict>,
    key: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let value = fields.get_item(key)?;
    if value.is_some() {
        fields.del_item(key)?;
    }
    Ok(value.filter(|parameter_value| !parameter_value.is_none()))
}

/// Translate a product maker into native construction terms, retaining relative
/// dates until the consumer selects a settlement date and quote.
#[pyfunction]
fn maker_inputs<'py>(py: Python<'py>, terms: &MakeInstrument) -> PyResult<Bound<'py, PyAny>> {
    let fields = terms.to_dict(py)?;
    let get = |key: &str| take_parameter(&fields, key);
    let kind = terms.kind();
    if !matches!(kind, "Loan" | "FixedRateDeposit") {
        return Err(invalid_value(format!(
            "Expected MakeLoan or MakeFixedRateDeposit, got Make{kind}"
        )));
    }
    let currency = get("currency")?.ok_or_else(|| invalid_value("Missing currency"))?;
    let currency = extract_currency(&currency)?;
    let start = get("start_date")?.as_ref().map(extract_date).transpose()?;
    let start_tenor = get("start_tenor")?
        .as_ref()
        .map(extract_period)
        .transpose()?;
    let end = get("maturity_date")?
        .as_ref()
        .map(extract_date)
        .transpose()?;
    let tenor = get("tenor")?.as_ref().map(extract_period).transpose()?;
    let identifier = get("identifier")?
        .map(|value| value.extract::<String>())
        .transpose()?;
    let notional = get("notional")?
        .map(|value| value.extract::<f64>())
        .transpose()?;
    let basis = get("day_counter")?
        .as_ref()
        .map(extract_day_counter)
        .transpose()?;
    macro_rules! dates {
        ($maker:expr) => {{
            let mut maker = $maker.with_currency(currency);
            if let Some(name) = identifier {
                maker = maker.with_identifier(name);
            }
            if let Some(amount) = notional {
                maker = maker.with_notional(amount);
            }
            if let Some(date) = start {
                maker = maker.with_start_date(date);
            } else if let Some(term) = start_tenor {
                maker = maker.with_start_tenor(term);
            }
            if let Some(term) = tenor {
                maker = maker.with_maturity_tenor(term);
            }
            if let Some(date) = end {
                maker = maker.with_maturity_date(date);
            }
            maker
        }};
    }
    let native_maker = if kind == "Loan" {
        let coupons = match get("coupons")? {
            Some(_) if basis.is_some() => {
                return Err(invalid_value("Supply coupons or day_counter, not both"))
            }
            Some(values) => extract_coupons(&values, "MakeLoan.coupons")?,
            None => vec![quantsupport::prelude::CashflowType::fixed(
                0.0,
                basis.unwrap_or(DayCounter::Actual360),
            )],
        };
        let mut loan = dates!(MakeLoan::<f64>::default()).with_coupons(coupons);
        if let Some(value) = get("repayment")? {
            loan = loan
                .with_repayment_structure(LoanRepaymentStructure::extract_native_terms(&value)?);
        }
        if let Some(value) = get("prepayment")? {
            loan = loan.with_prepayment_configuration(
                PrepaymentModelConfiguration::extract_native_terms(&value)?,
            );
        }
        if let Some(points) = get("prepayment_tenors")? {
            let mut values = Vec::new();
            for point in points.try_iter()? {
                let (tenor, rate) = point?.extract::<(Bound<'_, PyAny>, f64)>()?;
                values.push((extract_period(&tenor)?, rate));
            }
            loan = loan.with_prepayment_tenors(values);
        }
        if let Some(value) = get("credit_index")? {
            loan = loan.with_credit_curve_index(extract_market_index(&value)?);
        }
        if let Some(value) = get("recovery")? {
            loan = loan.with_recovery_fraction(value.extract()?);
        }
        if let Some(value) = get("amortization_rate")? {
            loan = loan.with_initial_amortization_rate(value.extract()?);
        }
        let schedule = LoanSchedule::from_fields(get)?;
        tagged_input(py, "Loan", &(schedule.clone().apply(loan), schedule))?
    } else {
        let rate = get("rate")?;
        let compounding = get("compounding")?
            .as_ref()
            .map(extract_compounding)
            .transpose()?
            .unwrap_or(Compounding::Simple);
        let frequency = get("rate_frequency")?
            .as_ref()
            .map(extract_frequency)
            .transpose()?
            .unwrap_or(Frequency::Annual);
        let index = get("discount_index")?
            .as_ref()
            .map(extract_market_index)
            .transpose()?;
        let mut deposit = dates!(MakeFixedRateDeposit::<f64>::default())
            .with_discount_index(index)
            .with_rate_definition(RateDefinition::new(
                basis.unwrap_or(DayCounter::Actual360),
                compounding,
                frequency,
            ));
        if let Some(rate) = rate {
            deposit = deposit.with_rate(rate.extract()?);
        }
        tagged_input(py, "FixedRateDeposit", &deposit)?
    };
    if let Some((key, _)) = fields.iter().next() {
        return Err(invalid_value(format!("Unknown Make{kind} parameter {key}")));
    }
    Ok(native_maker)
}
