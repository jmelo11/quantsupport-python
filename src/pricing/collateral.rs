//! Python bindings for the native collateral and fixed-income curve policies.
use std::collections::HashMap;

use crate::common::conversion::{extract_currency, extract_market_index, from_py, qs_err};
use pyo3::{prelude::*, types::PyDict};
use quantsupport::prelude::{
    Currency, FixedIncomeDiscountPolicy as QsFixedIncomePolicy, MarketIndex,
    SingleCurveCSADiscountPolicy as QsCsaPolicy,
};

/// Collateral currency and remuneration curve used by the single-curve CSA policy.
#[pyclass(
    module = "quantsupport",
    name = "SingleCurveCSADiscountPolicy",
    frozen,
    from_py_object
)]
#[derive(Clone)]
pub struct SingleCurveCSADiscountPolicy {
    collateral_currency: Currency,
    collateral_index: MarketIndex,
    collateral_curves: Vec<(Currency, MarketIndex)>,
}
impl From<QsCsaPolicy> for SingleCurveCSADiscountPolicy {
    fn from(policy: QsCsaPolicy) -> Self {
        Self {
            collateral_currency: policy.base_currency(),
            collateral_index: policy.collateral_index().clone(),
            collateral_curves: policy.collateral_curves().to_vec(),
        }
    }
}

impl SingleCurveCSADiscountPolicy {
    pub fn build(&self) -> QsCsaPolicy {
        let mut policy = QsCsaPolicy::new(self.collateral_index.clone(), self.collateral_currency);
        for (currency, index) in &self.collateral_curves {
            policy = policy.with_collateral_curve(*currency, index.clone());
        }
        policy
    }
}
#[pymethods]
impl SingleCurveCSADiscountPolicy {
    #[new]
    #[pyo3(signature = (collateral_currency, collateral_index, collateral_curves = None))]
    fn new(
        collateral_currency: &Bound<'_, PyAny>,
        collateral_index: &Bound<'_, PyAny>,
        collateral_curves: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        let mut curves = Vec::new();
        for (currency, index) in collateral_curves
            .into_iter()
            .flat_map(|curves| curves.iter())
        {
            curves.push((extract_currency(&currency)?, extract_market_index(&index)?));
        }
        Ok(Self::from(
            Self {
                collateral_currency: extract_currency(collateral_currency)?,
                collateral_index: extract_market_index(collateral_index)?,
                collateral_curves: curves,
            }
            .build(),
        ))
    }
    /// Builds a policy from collateral_currency, collateral_index and optional collateral_curves.
    #[staticmethod]
    fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Input {
            collateral_currency: Currency,
            collateral_index: MarketIndex,
            #[serde(default)]
            collateral_curves: HashMap<Currency, MarketIndex>,
        }
        let input: Input = from_py(obj, "CSA policy")?;
        Ok(Self::from(
            Self {
                collateral_currency: input.collateral_currency,
                collateral_index: input.collateral_index,
                collateral_curves: input.collateral_curves.into_iter().collect(),
            }
            .build(),
        ))
    }
    /// Per-currency discount curves that replace the collateral curves.
    #[getter]
    fn collateral_curves(
        &self,
    ) -> Vec<(
        crate::common::enums::Currency,
        crate::common::enums::MarketIndex,
    )> {
        self.collateral_curves
            .iter()
            .map(|(currency, index)| {
                (
                    (*currency).into(),
                    crate::common::enums::MarketIndex {
                        inner: index.clone(),
                    },
                )
            })
            .collect()
    }
    #[getter]
    fn collateral_currency(&self) -> crate::common::enums::Currency {
        self.collateral_currency.into()
    }
    #[getter]
    fn collateral_index(&self) -> crate::common::enums::MarketIndex {
        crate::common::enums::MarketIndex {
            inner: self.collateral_index.clone(),
        }
    }
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let curves: HashMap<Currency, MarketIndex> =
            self.collateral_curves.iter().cloned().collect();
        pythonize::pythonize(py, &serde_json::json!({"collateral_currency": self.collateral_currency, "collateral_index": self.collateral_index, "collateral_curves": curves})).map_err(qs_err)
    }
}

/// Select discount curves by the cashflow currency.
///
/// Parameters
/// ----------
/// discount_curve_by_currency : dict[Currency | str, MarketIndex | str]
///     Currency-to-curve mapping. Each index must identify a configured curve.
/// prefer_instrument_index : bool, optional
///     Use an instrument's discount index when present. Defaults to True.
///     Loans obtain their discount curve from the currency mapping.
///
/// Examples
/// --------
/// FixedIncomeDiscountPolicy(discount_curve_by_currency={Currency.EUR: MarketIndex.ESTR})
#[pyclass(
    module = "quantsupport",
    name = "FixedIncomeDiscountPolicy",
    frozen,
    from_py_object
)]
#[derive(Clone)]
pub struct FixedIncomeDiscountPolicy {
    discount_curve_by_currency: Vec<(Currency, MarketIndex)>,
    prefer_instrument_index: bool,
}
impl FixedIncomeDiscountPolicy {
    pub fn build(&self) -> QsFixedIncomePolicy {
        self.discount_curve_by_currency.iter().fold(
            QsFixedIncomePolicy::new(self.prefer_instrument_index),
            |policy, (currency, index)| policy.with_discount_curve_index(*currency, index.clone()),
        )
    }
}
#[pymethods]
impl FixedIncomeDiscountPolicy {
    /// Returns the currency-to-curve mapping and discount preference.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let indices = pyo3::types::PyDict::new(py);
        for (currency, index) in &self.discount_curve_by_currency {
            indices.set_item(
                currency.to_string(),
                pythonize::pythonize(py, index).map_err(qs_err)?,
            )?;
        }
        let result = pyo3::types::PyDict::new(py);
        result.set_item("discount_curve_by_currency", indices)?;
        result.set_item("prefer_instrument_index", self.prefer_instrument_index)?;
        Ok(result.into_any())
    }

    #[new]
    #[pyo3(signature = (discount_curve_by_currency, prefer_instrument_index = true))]
    fn new(
        discount_curve_by_currency: &Bound<'_, pyo3::types::PyDict>,
        prefer_instrument_index: bool,
    ) -> PyResult<Self> {
        let indices = discount_curve_by_currency
            .iter()
            .map(|(currency, index)| {
                Ok((extract_currency(&currency)?, extract_market_index(&index)?))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            discount_curve_by_currency: indices,
            prefer_instrument_index,
        })
    }
}

crate::common::representation::impl_dict_protocol!(
    SingleCurveCSADiscountPolicy,
    FixedIncomeDiscountPolicy
);
