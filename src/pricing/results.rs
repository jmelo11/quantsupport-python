//! Python view of [`quantsupport::prelude::EvaluationResults`].
//!
//! Tabular results (sensitivities, cashflows) are returned as pandas
//! DataFrames.

use pyo3::{pyclass, pymethods, types::PyAnyMethods, Bound, IntoPyObject, PyAny, PyResult, Python};
use quantsupport::prelude::{
    CashflowRow as NativeCashflowRow, CashflowsTable, CouponDetails, Date,
    EvaluationResults as QsEvaluationResults, SensitivityMap,
};
use quantsupport::utils::tools::sort_sensitivities_by_tenor;
use serde::Deserialize;

use crate::common::conversion::{dataframe, datetime_column, extract_date, from_py, qs_err};

/// A single cashflow row extracted from the Rust `CashflowsTable`.
#[derive(Clone)]
struct CashflowRow {
    coupon_details: Option<CouponDetails>,
    payment_date: String,
    cashflow_type: String,
    amount: f64,
    fixing: Option<f64>,
    accrual_period: f64,
    currency: String,
    caplet_strike: Option<f64>,
    floorlet_strike: Option<f64>,
    leg_index: usize,
}

impl From<NativeCashflowRow<'_>> for CashflowRow {
    fn from(row: NativeCashflowRow<'_>) -> Self {
        Self {
            coupon_details: row.coupon_details().cloned(),
            payment_date: row.payment_date().to_string(),
            cashflow_type: row.kind().to_string(),
            amount: row.amount(),
            fixing: row.fixing(),
            accrual_period: row.accrual_period(),
            currency: row.currency().to_string(),
            caplet_strike: row.caplet_strike(),
            floorlet_strike: row.floorlet_strike(),
            leg_index: row.leg_index(),
        }
    }
}

/// A cashflow supplied by a Python pricer, including optional contractual terms.
#[derive(Deserialize)]
struct CashflowInput {
    #[serde(default)]
    coupon_details: Option<CouponDetails>,
    payment_date: String,
    #[serde(rename = "type", alias = "cashflow_type")]
    cashflow_type: String,
    amount: f64,
    #[serde(default)]
    fixing: Option<f64>,
    #[serde(default)]
    accrual_period: f64,
    currency: String,
    #[serde(default)]
    caplet_strike: Option<f64>,
    #[serde(default)]
    floorlet_strike: Option<f64>,
    #[serde(default)]
    leg_index: usize,
}

impl From<CashflowInput> for CashflowRow {
    fn from(value: CashflowInput) -> Self {
        Self {
            coupon_details: value.coupon_details,
            payment_date: value.payment_date,
            cashflow_type: value.cashflow_type,
            amount: value.amount,
            fixing: value.fixing,
            accrual_period: value.accrual_period,
            currency: value.currency,
            caplet_strike: value.caplet_strike,
            floorlet_strike: value.floorlet_strike,
            leg_index: value.leg_index,
        }
    }
}

fn extract_sensitivities(obj: &Bound<'_, PyAny>) -> PyResult<Vec<(String, f64)>> {
    if let Ok(pairs) = obj.extract::<Vec<(String, f64)>>() {
        return Ok(pairs);
    }
    if let Ok(map) = obj.extract::<std::collections::HashMap<String, f64>>() {
        let mut pairs: Vec<_> = map.into_iter().collect();
        pairs.sort_by(|left, right| left.0.cmp(&right.0));
        return Ok(pairs);
    }
    Err(crate::common::errors::invalid_value(
        "sensitivities must be a mapping or an iterable of (pillar, value) pairs",
    ))
}

/// Preserve the original currency and distinguish principal, fees and coupons.
fn native_cashflows(rows: &[CashflowRow]) -> PyResult<CashflowsTable> {
    let mut flows = CashflowsTable::new();
    for row in rows {
        flows.add_cashflow(
            Date::from_str(&row.payment_date, "%Y-%m-%d").map_err(qs_err)?,
            row.cashflow_type.parse().map_err(qs_err)?,
            row.amount,
            row.fixing,
            row.accrual_period,
            row.currency.parse().map_err(qs_err)?,
            row.floorlet_strike,
            row.caplet_strike,
            row.leg_index,
        );
        if let Some(details) = &row.coupon_details {
            flows.set_last_coupon_details(details.clone());
        }
    }
    Ok(flows)
}

type FrameColumns<'py> = Vec<(&'static str, Bound<'py, PyAny>)>;

fn payment_columns<'py>(py: Python<'py>, rows: &[CashflowRow]) -> PyResult<FrameColumns<'py>> {
    let count = rows.len();
    let mut payment_date = Vec::with_capacity(count);
    let mut cashflow_type = Vec::with_capacity(count);
    let mut amount = Vec::with_capacity(count);
    let mut fixing = Vec::with_capacity(count);
    let mut accrual_period = Vec::with_capacity(count);
    let mut currency = Vec::with_capacity(count);
    let mut caplet_strike = Vec::with_capacity(count);
    let mut floorlet_strike = Vec::with_capacity(count);
    let mut leg_index = Vec::with_capacity(count);
    for row in rows {
        payment_date.push(row.payment_date.as_str());
        cashflow_type.push(row.cashflow_type.as_str());
        amount.push(row.amount);
        fixing.push(row.fixing);
        accrual_period.push(row.accrual_period);
        currency.push(row.currency.as_str());
        caplet_strike.push(row.caplet_strike);
        floorlet_strike.push(row.floorlet_strike);
        leg_index.push(row.leg_index);
    }
    Ok(vec![
        (
            "payment_date",
            datetime_column(py, payment_date.into_pyobject(py)?.into_any())?,
        ),
        ("type", cashflow_type.into_pyobject(py)?.into_any()),
        ("amount", amount.into_pyobject(py)?.into_any()),
        ("fixing", fixing.into_pyobject(py)?.into_any()),
        (
            "accrual_period",
            accrual_period.into_pyobject(py)?.into_any(),
        ),
        ("currency", currency.into_pyobject(py)?.into_any()),
        ("caplet_strike", caplet_strike.into_pyobject(py)?.into_any()),
        (
            "floorlet_strike",
            floorlet_strike.into_pyobject(py)?.into_any(),
        ),
        ("leg_index", leg_index.into_pyobject(py)?.into_any()),
    ])
}

/// Keep one entry per payment, including null values for non-coupon rows.
fn coupon_values<T>(
    rows: &[CashflowRow],
    extract: impl Fn(&CouponDetails) -> Option<T>,
) -> Vec<Option<T>> {
    rows.iter()
        .map(|row| row.coupon_details.as_ref().and_then(&extract))
        .collect()
}

fn coupon_columns<'py>(py: Python<'py>, rows: &[CashflowRow]) -> PyResult<FrameColumns<'py>> {
    let dates = |extract: fn(&CouponDetails) -> Option<Date>| {
        let values = coupon_values(rows, |terms| extract(terms).map(|date| date.to_string()));
        datetime_column(py, values.into_pyobject(py)?.into_any())
    };
    let indices = coupon_values(rows, |terms| terms.market_index().map(ToString::to_string));
    let notionals = coupon_values(rows, |terms| Some(terms.notional()));
    let rates = coupon_values(rows, CouponDetails::rate);
    let spreads = coupon_values(rows, CouponDetails::spread);
    let day_counts = coupon_values(rows, |terms| Some(format!("{:?}", terms.day_counter())));
    let overnight = coupon_values(rows, |terms| {
        terms
            .overnight_conventions()
            .map(|conventions| format!("{conventions:?}"))
    });
    let payoffs = coupon_values(rows, |terms| {
        terms.payoff().map(|payoff| format!("{payoff:?}"))
    });
    Ok(vec![
        ("fixing_date", dates(CouponDetails::fixing_date)?),
        ("accrual_start", dates(|terms| Some(terms.accrual_start()))?),
        ("accrual_end", dates(|terms| Some(terms.accrual_end()))?),
        ("market_index", indices.into_pyobject(py)?.into_any()),
        ("notional", notionals.into_pyobject(py)?.into_any()),
        ("rate", rates.into_pyobject(py)?.into_any()),
        ("spread", spreads.into_pyobject(py)?.into_any()),
        ("day_counter", day_counts.into_pyobject(py)?.into_any()),
        (
            "overnight_conventions",
            overnight.into_pyobject(py)?.into_any(),
        ),
        ("payoff", payoffs.into_pyobject(py)?.into_any()),
    ])
}

/// Results of evaluating a trade.
#[pyclass(module = "quantsupport", name = "EvaluationResults", subclass, dict)]
pub struct EvaluationResults {
    evaluation_date: quantsupport::prelude::Date,
    identifier: String,
    price: Option<f64>,
    yield_to_maturity: Option<f64>,
    modified_duration: Option<f64>,
    z_spread: Option<f64>,
    oas: Option<f64>,
    fair_rate: Option<f64>,
    accrued_amount: Option<f64>,
    sensitivities: Option<Vec<(String, f64)>>,
    cashflows: Option<Vec<CashflowRow>>,
}

impl EvaluationResults {
    pub(crate) fn to_qs(&self) -> PyResult<QsEvaluationResults> {
        let mut result = QsEvaluationResults::new(self.evaluation_date, self.identifier.clone());
        if let Some(value) = self.price {
            result = result.with_price(value);
        }
        if let Some(value) = self.yield_to_maturity {
            result = result.with_ytm(value);
        }
        if let Some(value) = self.modified_duration {
            result = result.with_modified_duration(value);
        }
        if let Some(value) = self.z_spread {
            result = result.with_z_spread(value);
        }
        if let Some(value) = self.oas {
            result = result.with_oas(value);
        }
        if let Some(value) = self.fair_rate {
            result = result.with_fair_rate(value);
        }
        if let Some(amount) = self.accrued_amount {
            result = result.with_accrued_amount(amount);
        }
        if let Some(pairs) = &self.sensitivities {
            let (keys, values): (Vec<_>, Vec<_>) = pairs.iter().cloned().unzip();
            result = result.with_sensitivities(
                SensitivityMap::default()
                    .with_instrument_keys(&keys)
                    .with_exposure(&values),
            );
        }
        if let Some(rows) = &self.cashflows {
            result = result.with_cashflows(native_cashflows(rows)?);
        }
        Ok(result)
    }

    pub fn from_qs(res: &QsEvaluationResults) -> PyResult<Self> {
        let sensitivities = res.sensitivities().map(sensitivity_pairs).transpose()?;
        let cashflows = res
            .cashflows()
            .map(|table| table.rows().map(CashflowRow::from).collect());
        Ok(Self {
            evaluation_date: res.evaluation_date(),
            identifier: res.identifier().to_string(),
            price: res.price(),
            yield_to_maturity: res.ytm(),
            modified_duration: res.modified_duration(),
            z_spread: res.z_spread(),
            oas: res.oas(),
            fair_rate: res.fair_rate(),
            accrued_amount: res.accrued_amount(),
            sensitivities,
            cashflows,
        })
    }
}

/// Check alignment before pairing risk factors with derivatives, preserving raw duplicates.
fn sensitivity_pairs(risk: &SensitivityMap) -> PyResult<Vec<(String, f64)>> {
    let labels = risk.instrument_keys();
    let exposures = risk.exposure();
    if labels.len() != exposures.len() {
        return Err(crate::common::errors::invalid_value(format!(
            "{} risk labels for {} exposures",
            labels.len(),
            exposures.len()
        )));
    }
    Ok(labels
        .iter()
        .cloned()
        .zip(exposures.iter().copied())
        .collect())
}

#[pymethods]
impl EvaluationResults {
    /// Creates results from a Python pricer.
    ///
    /// `sensitivities` accepts either a mapping or `(pillar, value)` pairs.
    /// `cashflows` accepts dictionaries with the same columns exposed by the
    /// `cashflows` DataFrame property.
    #[new]
    #[pyo3(signature = (
        evaluation_date,
        identifier,
        price = None,
        yield_to_maturity = None,
        modified_duration = None,
        z_spread = None,
        oas = None,
        fair_rate = None,
        sensitivities = None,
        cashflows = None,
        accrued_amount = None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        evaluation_date: &Bound<'_, PyAny>,
        identifier: String,
        price: Option<f64>,
        yield_to_maturity: Option<f64>,
        modified_duration: Option<f64>,
        z_spread: Option<f64>,
        oas: Option<f64>,
        fair_rate: Option<f64>,
        sensitivities: Option<&Bound<'_, PyAny>>,
        cashflows: Option<&Bound<'_, PyAny>>,
        accrued_amount: Option<f64>,
    ) -> PyResult<Self> {
        let sensitivities = sensitivities.map(extract_sensitivities).transpose()?;
        let cashflows = cashflows
            .map(|value| {
                from_py::<Vec<CashflowInput>>(value, "cashflows")
                    .map(|rows| rows.into_iter().map(Into::into).collect())
            })
            .transpose()?;
        Ok(Self {
            evaluation_date: extract_date(evaluation_date)?,
            identifier,
            price,
            yield_to_maturity,
            modified_duration,
            z_spread,
            oas,
            fair_rate,
            accrued_amount,
            sensitivities,
            cashflows,
        })
    }

    /// Reference or as-of date of the evaluation.
    #[getter]
    fn evaluation_date(&self) -> crate::time::Date {
        crate::time::Date {
            inner: self.evaluation_date,
        }
    }

    /// Evaluated instrument identifier.
    #[getter]
    fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Net present value, if `"Value"` was requested.
    #[getter]
    fn price(&self) -> Option<f64> {
        self.price
    }

    /// Yield to maturity, if requested and supported by the pricer.
    #[getter]
    fn yield_to_maturity(&self) -> Option<f64> {
        self.yield_to_maturity
    }

    /// Modified duration, if requested and supported by the pricer.
    #[getter]
    fn modified_duration(&self) -> Option<f64> {
        self.modified_duration
    }

    /// Z-spread, if requested and supported by the pricer.
    #[getter]
    fn z_spread(&self) -> Option<f64> {
        self.z_spread
    }

    /// OAS, if requested and supported by the pricer.
    #[getter]
    fn oas(&self) -> Option<f64> {
        self.oas
    }

    /// Fair rate for the target selected by Request.FairRate(index), if requested.
    #[getter]
    fn fair_rate(&self) -> Option<f64> {
        self.fair_rate
    }

    /// Signed, undiscounted coupon interest for Request.AccruedAmount(start, end).
    #[getter]
    fn accrued_amount(&self) -> Option<f64> {
        self.accrued_amount
    }

    /// Sensitivities as a DataFrame with columns pillar/value (duplicated
    /// pillars summed, sorted by tenor/date), if `"Sensitivities"` was requested.
    #[getter]
    fn sensitivities<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let Some(pairs) = &self.sensitivities else {
            return Ok(None);
        };
        let mut map = std::collections::BTreeMap::new();
        for (pillar, exposure) in pairs {
            *map.entry(pillar.clone()).or_insert(0.0) += exposure;
        }
        let (pillars, values): (Vec<String>, Vec<f64>) = map.into_iter().unzip();
        let risk = SensitivityMap::default()
            .with_instrument_keys(&pillars)
            .with_exposure(&values);
        let risk = sort_sensitivities_by_tenor(&risk, self.evaluation_date);
        Ok(Some(dataframe(
            py,
            &[
                (
                    "pillar",
                    risk.instrument_keys()
                        .to_vec()
                        .into_pyobject(py)?
                        .into_any(),
                ),
                (
                    "value",
                    risk.exposure().to_vec().into_pyobject(py)?.into_any(),
                ),
            ],
        )?))
    }

    /// Raw sensitivities as an ordered list of `(pillar_label, exposure)` tuples.
    #[getter]
    fn raw_sensitivities(&self) -> Option<Vec<(String, f64)>> {
        self.sensitivities.clone()
    }

    /// Signed payments grouped by date and currency, separating interest and capital.
    /// Amounts use payment dates; no allocation to accrual periods is performed.
    #[getter]
    fn cashflow_summary<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let Some(cashflows) = &self.cashflows else {
            return Ok(None);
        };
        let flows = native_cashflows(cashflows)?;
        let rows = quantsupport::prelude::summarize_cashflows(&flows).map_err(qs_err)?;
        Ok(Some(dataframe(
            py,
            &[
                (
                    "payment_date",
                    datetime_column(
                        py,
                        rows.iter()
                            .map(|row| row.payment_date().to_string())
                            .collect::<Vec<_>>()
                            .into_pyobject(py)?
                            .into_any(),
                    )?,
                ),
                (
                    "currency",
                    rows.iter()
                        .map(|row| row.currency().to_string())
                        .collect::<Vec<_>>()
                        .into_pyobject(py)?
                        .into_any(),
                ),
                (
                    "interest",
                    rows.iter()
                        .map(|row| row.interest())
                        .collect::<Vec<_>>()
                        .into_pyobject(py)?
                        .into_any(),
                ),
                (
                    "capital",
                    rows.iter()
                        .map(|row| row.capital())
                        .collect::<Vec<_>>()
                        .into_pyobject(py)?
                        .into_any(),
                ),
                (
                    "other",
                    rows.iter()
                        .map(|row| row.other())
                        .collect::<Vec<_>>()
                        .into_pyobject(py)?
                        .into_any(),
                ),
                (
                    "total",
                    rows.iter()
                        .map(|row| row.total())
                        .collect::<Vec<_>>()
                        .into_pyobject(py)?
                        .into_any(),
                ),
            ],
        )?))
    }

    /// Cashflow table with contractual coupon terms, if `"Cashflows"` was requested.
    /// Includes fixing indices, accrual dates, signed notionals, weighted quotes
    /// and conventions preserved through portfolio aggregation.
    #[getter]
    fn cashflows<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let Some(rows) = &self.cashflows else {
            return Ok(None);
        };
        let mut columns = payment_columns(py, rows)?;
        columns.extend(coupon_columns(py, rows)?);
        dataframe(py, &columns).map(Some)
    }

    fn __repr__(&self) -> String {
        format!(
            "EvaluationResults(identifier='{}', evaluation_date='{}', price={:?}, z_spread={:?}, OAS={:?}, fair_rate={:?}, sensitivities={}, cashflows={})",
            self.identifier,
            self.evaluation_date,
            self.price,
            self.z_spread,
            self.oas,
            self.fair_rate,
            self.sensitivities.is_some(),
            self.cashflows.is_some(),
        )
    }
}

#[cfg(test)]
mod tests {
    use pyo3::Python;
    use quantsupport::prelude::SensitivityMap;

    use super::sensitivity_pairs;

    #[test]
    fn incomplete_native_risk_rows_are_rejected_before_conversion() {
        Python::initialize();
        let missing_value = SensitivityMap::default().with_instrument_keys(&["SOFR".into()]);
        let missing_label = SensitivityMap::default().with_exposure(&[1.0]);
        for invalid in [missing_value, missing_label] {
            assert!(sensitivity_pairs(&invalid).is_err());
        }
    }
}
