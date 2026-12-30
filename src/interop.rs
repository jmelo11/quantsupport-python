//! Portable numerical inputs for separately compiled extensions.
//!
//! Resolved trades and product makers use versioned native byte buffers.
//! Each extension owns its Rust objects, allocator and recording tape.
//! Only the pricing package constructs the Python instruments.

use pyo3::{
    prelude::*,
    types::{PyBytes, PyDict, PyTuple},
};
use quantsupport::prelude::{
    Compounding, DayCounter, FixedRateBondTrade, FixedRateDepositTrade, Frequency, LoanTrade,
    MakeFixedRateDeposit, MakeLoan, RateDefinition, SwapTrade, Trade as _,
};
use quantsupport::utils::errors::QSError;
use serde::{de::DeserializeOwned, Serialize};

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
    module.add_function(wrap_pyfunction!(trade_batch_v1, module)?)?;
    module.add_function(wrap_pyfunction!(signed_loan_v1, module)?)?;
    module.add_function(wrap_pyfunction!(signed_deposit_v1, module)?)?;
    module.add_function(wrap_pyfunction!(datetime_column, module)?)?;
    module.add_function(wrap_pyfunction!(dataframe_from_dict, module)?)?;
    module.add_function(wrap_pyfunction!(maker_inputs_v1, module)?)?;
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

/// Append one resolved instrument to the current batch. Version 1 is a
/// sequence of Postcard (product name, native f64 trade) pairs. The product
/// name determines the concrete type. Keep the two bindings on the same
/// QuantSupport revision and change the protocol version for layout changes.
fn append_position(buffer: Vec<u8>, kind: &str, position: &impl Serialize) -> PyResult<Vec<u8>> {
    postcard::to_extend(&(kind, position), buffer)
        .map_err(|error| qs_err(QSError::SerializationErr(error.to_string())))
}

/// Export the original signed positions in order, preserving duplicates,
/// resolved schedules, observations and trade-level principal overrides.
/// Only the immutable batch bytes cross the extension boundary.
#[pyfunction]
fn trade_batch_v1<'py>(
    py: Python<'py>,
    trades: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyBytes>> {
    let mut buffer = Vec::new();
    for item in trades.iter() {
        let trade = item.extract::<PyRef<'_, Trade>>()?;
        let product = trade.instrument_bound(py);
        buffer = if product.is_instance_of::<Loan>() {
            let loan = product.extract::<PyRef<'_, Loan>>()?;
            append_position(buffer, "Loan", &loan.build_numeric_trade(&trade)?)?
        } else if product.is_instance_of::<Swap>() {
            let swap = product.extract::<PyRef<'_, Swap>>()?;
            append_position(
                buffer,
                "Swap",
                &SwapTrade::<f64>::from(swap.build_trade_dual(&trade)?),
            )?
        } else if product.is_instance_of::<FixedRateDeposit>() {
            let deposit = product.extract::<PyRef<'_, FixedRateDeposit>>()?;
            append_position(
                buffer,
                "FixedRateDeposit",
                &FixedRateDepositTrade::<f64>::from(deposit.build_trade_dual(&trade)?),
            )?
        } else if product.is_instance_of::<FixedRateBond>() {
            let bond = product.extract::<PyRef<'_, FixedRateBond>>()?;
            append_position(
                buffer,
                "FixedRateBond",
                &FixedRateBondTrade::<f64>::from(bond.build_trade_dual(&trade)?),
            )?
        } else {
            return Err(invalid_type(
                product,
                "Loan, FixedRateDeposit, FixedRateBond or Swap",
                Some("trade.instrument"),
            ));
        };
    }
    Ok(PyBytes::new(py, &buffer))
}

/// Encode terms once, including private schedule conventions that travel
/// back unchanged when another extension returns an issued loan.
fn encode_terms<'py>(py: Python<'py>, value: &impl Serialize) -> PyResult<Bound<'py, PyBytes>> {
    let buffer = postcard::to_stdvec(value)
        .map_err(|error| qs_err(QSError::SerializationErr(error.to_string())))?;
    Ok(PyBytes::new(py, &buffer))
}

/// A signed contract or its conventions must occupy the entire input.
fn decode_terms<T: DeserializeOwned>(input: &[u8]) -> PyResult<T> {
    let (value, remaining) = postcard::take_from_bytes(input)
        .map_err(|error| qs_err(QSError::DeserializationErr(error.to_string())))?;
    if !remaining.is_empty() {
        return Err(qs_err(QSError::DeserializationErr(
            "Trailing bytes in native instrument terms".into(),
        )));
    }
    Ok(value)
}

/// Keep both the issued cash flows and the conventions used to generate them.
#[pyfunction]
fn signed_loan_v1(py: Python<'_>, position: &[u8], schedule: &[u8]) -> PyResult<Trade> {
    let trade: LoanTrade<f64> = decode_terms(position)?;
    let loan = Loan::from_issued(trade.instrument(), decode_terms(schedule)?)?;
    Ok(Trade::signed(
        Py::<Loan>::new(py, loan)?.into_any(),
        trade.trade_date(),
        trade.side(),
        Some(trade.instrument().notional()),
    ))
}

/// Retain the issue rate and signed principal of a resolved deposit.
#[pyfunction]
fn signed_deposit_v1(py: Python<'_>, position: &[u8]) -> PyResult<Trade> {
    let trade: FixedRateDepositTrade<f64> = decode_terms(position)?;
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
fn maker_inputs_v1<'py>(py: Python<'py>, terms: &MakeInstrument) -> PyResult<Bound<'py, PyBytes>> {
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
        let conventions = postcard::to_stdvec(&schedule)
            .map_err(|error| qs_err(QSError::SerializationErr(error.to_string())))?;
        encode_terms(py, &("Loan", schedule.apply(loan), conventions))?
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
        encode_terms(py, &("FixedRateDeposit", deposit))?
    };
    if let Some((key, _)) = fields.iter().next() {
        return Err(invalid_value(format!("Unknown Make{kind} parameter {key}")));
    }
    Ok(native_maker)
}
