//! Typed loan terms with the same serialization as the native contracts.

use pyo3::{pyclass, pymethods, Bound, PyAny, PyResult, Python};
use quantsupport::prelude::{
    LoanRepaymentStructure as QsLoanRepaymentStructure, PrepaymentModel as _,
    PrepaymentModelConfiguration as QsPrepaymentModelConfiguration,
};

use crate::common::conversion::{extract_date, from_py, qs_err};

/// French amortization, bullet repayment, or a residual balloon.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct LoanRepaymentStructure {
    /// Native principal amortization terms serialized by the Python wrapper.
    inner: QsLoanRepaymentStructure,
}

#[pymethods]
impl LoanRepaymentStructure {
    /// Contractual principal schedule from level initial instalments.
    ///
    /// The initial amortization rate and coupon accrual fractions determine
    /// contractual principal. The pricer recalculates projected instalments
    /// at each reset while preserving the original contract.
    #[staticmethod]
    fn french() -> Self {
        Self {
            inner: QsLoanRepaymentStructure::French,
        }
    }

    /// Interest only until the final principal payment.
    #[staticmethod]
    fn bullet() -> Self {
        Self {
            inner: QsLoanRepaymentStructure::Bullet,
        }
    }

    /// French instalments with a residual fraction of original principal.
    ///
    /// ``residual_fraction`` must be finite and in [0, 1]. A value of
    /// 0.25 reserves 25% of original principal for maturity. Prepayment reduces
    /// the expected balloon proportionally without changing the contract.
    ///
    /// Raises
    /// ------
    /// QuantSupportValueError
    ///     The residual fraction is nonfinite or lies outside [0, 1].
    #[staticmethod]
    fn balloon(residual_fraction: f64) -> PyResult<Self> {
        let inner = QsLoanRepaymentStructure::Balloon { residual_fraction };
        inner.validate_parameters().map_err(qs_err)?;
        Ok(Self { inner })
    }
}

/// Describe early repayment of principal in loan valuation and balance sheet simulation.
///
/// A conditional prepayment rate (CPR) is the annual share of surviving
/// principal expected to repay early. The interval fraction applies after
/// scheduled amortization. With 100,000 outstanding, 20,000 due and a
/// conditional interval fraction of 10%, the borrower prepays 8,000 and
/// 72,000 remains. Future instalments shrink with the remaining balance.
///
/// A loan uses its assumption on coupon dates. A portfolio can override
/// it for all existing and newly issued loans with a common review
/// calendar and exposure day count via Portfolio.set_prepayment_model.
///
/// Rates are annual decimals. For example, 0.19 means 19% annual CPR,
/// which gives a 10% conditional repayment over half a year. Factories
/// and from_dict raise QuantSupportValueError for invalid assumptions.
#[pyclass(module = "quantsupport", frozen, from_py_object)]
#[derive(Clone)]
pub struct PrepaymentModelConfiguration {
    /// Native annual CPR parameters serialized by the Python wrapper.
    inner: QsPrepaymentModelConfiguration,
}

#[pymethods]
impl PrepaymentModelConfiguration {
    /// No unscheduled principal payments.
    #[staticmethod]
    fn no_prepayment() -> Self {
        Self {
            inner: QsPrepaymentModelConfiguration::None,
        }
    }

    /// Apply a constant annual conditional prepayment rate to surviving principal.
    ///
    /// For an exposure of t years the fraction is 1 - (1 - cpr)**t.
    /// A portfolio override measures exposure with its specified day count.
    ///
    /// Parameters
    /// ----------
    /// cpr : float
    ///     Annual conditional prepayment rate as a finite decimal fraction
    ///     in [0, 1]. The factory checks it immediately. Interval prepayment
    ///     probability is 1 - (1 - cpr)**year_fraction. At loan level one
    ///     full month uses 1/12 of a year. Other intervals use the
    ///     coupon's accrual fraction.
    ///
    /// Returns
    /// -------
    /// PrepaymentModelConfiguration
    ///     Constant annual CPR applied after scheduled principal payments.
    ///
    /// Raises
    /// ------
    /// QuantSupportValueError
    ///     The annual CPR is nonfinite or lies outside [0, 1].
    #[staticmethod]
    fn constant_annual_cpr(cpr: f64) -> PyResult<Self> {
        let inner = QsPrepaymentModelConfiguration::constant_cpr(cpr).map_err(qs_err)?;
        Ok(Self { inner })
    }

    /// Dated annual CPRs, supplied as (effective_date, cpr) pairs.
    ///
    /// Supply at least one pair with strictly increasing dates and annual
    /// decimal CPRs in [0, 1]. Each interval uses the most recent rate at its
    /// start. CPR is zero before the first date and flat after the final date.
    /// A change during an interval first affects the next interval.
    ///
    /// Raises
    /// ------
    /// QuantSupportValueError
    ///     A rate is invalid, the curve is empty or dates fail to increase strictly.
    #[staticmethod]
    fn dated_annual_cpr(points: Vec<(Bound<'_, PyAny>, f64)>) -> PyResult<Self> {
        let points = points
            .into_iter()
            .map(|(date, cpr)| Ok((extract_date(&date)?, cpr)))
            .collect::<PyResult<Vec<_>>>()?;
        let inner = QsPrepaymentModelConfiguration::dated_cpr(points).map_err(qs_err)?;
        Ok(Self { inner })
    }

    /// Increase the annual CPR when refinancing offers a cheaper rate.
    ///
    /// With a 5% loan coupon, a 3% benchmark, multiplier two and base CPR
    /// of 4%, annual CPR rises to 8% if the cap permits it. Set the index
    /// with refinancing_benchmark_index in a loan pricing configuration.
    ///
    /// Use min(maximum_cpr, base_cpr + incentive_multiplier * max(coupon - benchmark, 0)).
    /// The multiplier is nonnegative and 0 <= base_cpr <= maximum_cpr <= 1.
    ///
    /// Raises
    /// ------
    /// QuantSupportValueError
    ///     The rates or multiplier are invalid or the base exceeds the cap.
    #[staticmethod]
    fn refinancing_incentive(
        base_cpr: f64,
        incentive_multiplier: f64,
        maximum_cpr: f64,
    ) -> PyResult<Self> {
        let inner = QsPrepaymentModelConfiguration::refinancing_incentive(
            base_cpr,
            incentive_multiplier,
            maximum_cpr,
        )
        .map_err(qs_err)?;
        Ok(Self { inner })
    }
}

macro_rules! serialized_terms {
    ($name:ident, $native:ty, $label:literal) => {
        impl $name {
            /// Read the same economic terms from signed contracts, templates and dictionaries.
            /// The native implementation checks its own constraints before use.
            pub fn extract_native_terms(obj: &Bound<'_, PyAny>) -> PyResult<$native> {
                let terms = from_py::<$native>(obj, $label)?;
                terms.validate_parameters().map_err(qs_err)?;
                Ok(terms)
            }

            /// Borrow the native assumption for projection or loan pricing.
            pub const fn native(&self) -> &$native {
                &self.inner
            }
        }

        #[pymethods]
        impl $name {
            /// Loads the native JSON-compatible representation.
            ///
            /// Accepts tagged dictionaries and legacy unit-variant strings.
            /// The native model checks economic constraints immediately.
            /// Invalid parameters raise QuantSupportValueError.
            #[staticmethod]
            fn from_dict(obj: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    inner: Self::extract_native_terms(obj)?,
                })
            }

            /// Returns the native JSON-compatible representation.
            ///
            /// All variants serialize as tagged dictionaries, including unit
            /// variants with a None value. Suitable for ``from_dict()``
            /// or embedding in Loan construction parameters.
            fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                crate::common::representation::to_dict(py, &self.inner)
            }
        }
    };
}

serialized_terms!(
    LoanRepaymentStructure,
    QsLoanRepaymentStructure,
    "loan repayment"
);
serialized_terms!(
    PrepaymentModelConfiguration,
    QsPrepaymentModelConfiguration,
    "prepayment"
);

impl_dict_protocol!(LoanRepaymentStructure, PrepaymentModelConfiguration);
