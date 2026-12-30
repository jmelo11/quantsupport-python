//! Exposure profiles and valuation adjustments.

use crate::common::conversion::{dataframe, datetime_column};
use pyo3::{pyclass, pymethods, Bound, IntoPyObject, PyAny, PyResult, Python};
use quantsupport::prelude::{CDSSpreadSensitivity, ExposureResult, XVAValue};

/// Per-netting-set exposure profile (EPE / ENE / EE by date).
#[pyclass(module = "quantsupport", name = "ExposureProfile", from_py_object)]
#[derive(Clone)]
pub struct ExposureProfile {
    #[pyo3(get)]
    netting_set: String,
    dates: Vec<String>,
    epe: Vec<f64>,
    ene: Vec<f64>,
    ee: Vec<f64>,
}

#[pymethods]
impl ExposureProfile {
    /// Exposure profile as a DataFrame with columns date/epe/ene/ee.
    fn to_dataframe<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        dataframe(
            py,
            &[
                (
                    "date",
                    datetime_column(py, self.dates.clone().into_pyobject(py)?.into_any())?,
                ),
                ("epe", self.epe.clone().into_pyobject(py)?.into_any()),
                ("ene", self.ene.clone().into_pyobject(py)?.into_any()),
                ("ee", self.ee.clone().into_pyobject(py)?.into_any()),
            ],
        )
    }

    fn __repr__(&self) -> String {
        format!(
            "ExposureProfile(netting_set='{}', dates={})",
            self.netting_set,
            self.dates.len()
        )
    }
}

/// Result of an XVA engine run.
#[pyclass(module = "quantsupport", name = "XvaResult")]
pub struct XvaResult {
    xva_values: Vec<XVAValue>,
    sensitivities: Vec<(String, f64)>,
    cs01: Vec<CDSSpreadSensitivity>,
    exposures: Vec<ExposureProfile>,
}

impl XvaResult {
    /// Retains pre-margin exposure means, adjustments and risk without storing simulated paths.
    pub fn from_qs(result: &ExposureResult, cs01: Vec<CDSSpreadSensitivity>) -> Self {
        let mut exposures = Vec::with_capacity(result.cubes().len());
        for cube in result.cubes() {
            let (epe, ene, ee) = cube.exposure_profiles();
            exposures.push(ExposureProfile {
                netting_set: cube.trade_id().to_owned(),
                dates: cube.dates().iter().map(ToString::to_string).collect(),
                epe,
                ene,
                ee,
            });
        }
        let xva_values = result.xva_values().unwrap_or_default().to_vec();
        let mut sensitivities = result.sensitivities().unwrap_or_default().to_vec();
        sensitivities.sort_by(|a, b| a.0.cmp(&b.0));
        Self {
            xva_values,
            sensitivities,
            cs01,
            exposures,
        }
    }
}

#[pymethods]
impl XvaResult {
    /// XVA values as a DataFrame with columns netting_set/measure/value.
    #[getter]
    fn xva_values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mut netting_sets = Vec::with_capacity(self.xva_values.len());
        let mut measure = Vec::with_capacity(self.xva_values.len());
        let mut value = Vec::with_capacity(self.xva_values.len());
        for adjustment in &self.xva_values {
            netting_sets.push(adjustment.netting_set());
            measure.push(adjustment.measure());
            value.push(adjustment.value());
        }
        dataframe(
            py,
            &[
                ("netting_set", netting_sets.into_pyobject(py)?.into_any()),
                ("measure", measure.into_pyobject(py)?.into_any()),
                ("value", value.into_pyobject(py)?.into_any()),
            ],
        )
    }

    /// Sensitivities as a DataFrame with columns parameter/value.
    /// Aggregator parameters are prefixed with the netting-set name
    /// (e.g. `"clientA.CVA.credit_spread"`).
    #[getter]
    fn sensitivities<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (labels, values): (Vec<String>, Vec<f64>) = self.sensitivities.iter().cloned().unzip();
        dataframe(
            py,
            &[
                ("parameter", labels.into_pyobject(py)?.into_any()),
                ("value", values.into_pyobject(py)?.into_any()),
            ],
        )
    }

    /// CVA change in reporting currency per basis point of CDS par spread.
    /// Empty unless include_cs01 was requested for a calibrated credit curve.
    #[getter]
    fn cs01<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mut netting_sets = Vec::with_capacity(self.cs01.len());
        let mut quotes = Vec::with_capacity(self.cs01.len());
        let mut currencies = Vec::with_capacity(self.cs01.len());
        let mut amounts = Vec::with_capacity(self.cs01.len());
        for risk in &self.cs01 {
            netting_sets.push(risk.netting_set());
            quotes.push(risk.quote());
            currencies.push(risk.currency().to_string());
            amounts.push(risk.amount_per_bp());
        }
        dataframe(
            py,
            &[
                ("netting_set", netting_sets.into_pyobject(py)?.into_any()),
                ("quote", quotes.into_pyobject(py)?.into_any()),
                ("currency", currencies.into_pyobject(py)?.into_any()),
                ("amount_per_bp", amounts.into_pyobject(py)?.into_any()),
            ],
        )
    }

    /// Per-netting-set exposure profiles.
    #[getter]
    fn exposures(&self) -> Vec<ExposureProfile> {
        self.exposures.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "XvaResult(xva_values={}, exposures={})",
            self.xva_values.len(),
            self.exposures.len()
        )
    }
}
