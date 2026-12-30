//! Native contractual loans and position conversion.

use crate::{
    common::{
        conversion::{
            dataframe, datetime_column, extract_business_day_convention, extract_calendar,
            extract_currency, extract_date, extract_date_generation_rule, extract_frequency,
            extract_market_index, extract_period, qs_err,
        },
        enums::Currency,
    },
    instruments::{
        coupons::{coupon_specification, extract_coupons},
        loan_terms,
    },
    pricing::{
        context::PricingContext,
        extension::{Instrument, Trade},
    },
};
use pyo3::{
    prelude::*,
    types::{PyDict, PyType},
};
use quantsupport::prelude::{
    BusinessDayConvention, Calendar, CashflowType, Currency as QsCurrency, Date,
    DateGenerationRule, Frequency, Instrument as _, Loan as QsLoan, LoanRepaymentStructure,
    LoanTrade, MakeInstrument, MakeLoan, MarketIndex, Period, PrepaymentModelConfiguration,
    QSError, Recorded, Scalar,
};
use std::{collections::HashSet, sync::Arc};

/// Construction conventions retained for serialization and notional overrides.
/// The native loan itself stores the resolved leg and all economic terms.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LoanSchedule {
    payment_frequency: Option<Frequency>,
    fixing_frequency: Option<Frequency>,
    fixing_lag: Option<i32>,
    index_tenor: Option<Period>,
    calendar: Option<Calendar>,
    business_day_convention: Option<BusinessDayConvention>,
    date_generation_rule: Option<DateGenerationRule>,
    end_of_month: Option<bool>,
    first_coupon_date: Option<Date>,
    next_to_last_coupon_date: Option<Date>,
    first_coupon_tenor: Option<Period>,
    next_to_last_coupon_tenor: Option<Period>,
}

impl LoanSchedule {
    pub fn from_fields<'py>(
        get: impl Fn(&str) -> PyResult<Option<Bound<'py, PyAny>>>,
    ) -> PyResult<Self> {
        macro_rules! schedule {
            ($($key:ident => $convert:path),* $(,)?) => {
                Self {
                    $($key: get(stringify!($key))?.as_ref().map($convert).transpose()?,)*
                }
            };
        }
        Ok(schedule! {
            payment_frequency => extract_frequency,
            fixing_frequency => extract_frequency,
            fixing_lag => PyAnyMethods::extract,
            index_tenor => extract_period,
            calendar => extract_calendar,
            business_day_convention => extract_business_day_convention,
            date_generation_rule => extract_date_generation_rule,
            end_of_month => PyAnyMethods::extract,
            first_coupon_date => extract_date,
            next_to_last_coupon_date => extract_date,
            first_coupon_tenor => extract_period,
            next_to_last_coupon_tenor => extract_period,
        })
    }

    pub fn apply<T: Scalar>(self, mut maker: MakeLoan<T>) -> MakeLoan<T> {
        macro_rules! apply {
            ($($key:ident => $setter:ident),* $(,)?) => {
                $(if let Some(value) = self.$key {
                    maker = maker.$setter(value);
                })*
            };
        }
        apply! {
            payment_frequency => with_payment_frequency,
            fixing_frequency => with_coupon_reset_frequency,
            fixing_lag => with_fixing_lag_business_days,
            index_tenor => with_index_observation_tenor,
            calendar => with_calendar,
            business_day_convention => with_business_day_convention,
            date_generation_rule => with_date_generation_rule,
            end_of_month => with_end_of_month,
            first_coupon_date => with_first_coupon_date,
            next_to_last_coupon_date => with_next_to_last_coupon_date,
            first_coupon_tenor => with_first_coupon_tenor,
            next_to_last_coupon_tenor => with_next_to_last_coupon_tenor,
        }
        maker
    }
}

/// A native loan contract; rates and CPRs are fractions, not percentages.
///
/// Floating amortizing principal needs an explicit initial amortization rate or
/// construction context. The contractual leg is retained while French projected
/// principal is recalculated at coupon/reset changes. Market rates,
/// prepayment, and default are applied during valuation through ``Trade`` and
/// ``PricingContext``. Dates and enums accept their typed values
/// or string representations; coupons, repayment, and prepayment terms also accept
/// their native JSON-compatible representations.
///
/// Constructs and validates the contractual coupon and principal schedule.
///
/// Parameters
/// ----------
/// identifier : str
///     Nonempty contract identifier.
/// start_date, maturity_date : Date, datetime.date or str
///     Origination and final accrual dates, with start before maturity.
/// notional : float
///     Finite, strictly positive principal in the contract currency.
/// coupons : list[FixedRateCoupon, FloatingRateCoupon, OptionEmbeddedCoupon, or dict]
///     Positional coupon definitions, as for SteppedCouponBond. The last entry
///     repeats through maturity; each entry uses a native coupon class.
///     Accrual day counters belong to coupons. Floating coupons use their explicit
///     day counter, or the index convention when omitted; amortization uses the
///     same accrual conventions as interest.
/// currency : enum or str
///     Payment currency; the pricing policy selects the discount curve.
/// repayment : LoanRepaymentStructure, str or dict, optional
///     French by default; bullet and balloon schedules are also supported.
/// payment_frequency, fixing_frequency : Frequency or str, optional
///     Payments default to monthly. Resets default to index metadata, or the
///     payment frequency for daily indices, and must align with accrual dates.
/// prepayment : PrepaymentModelConfiguration, str or dict, optional
///     Conditional prepayment model; defaults to none. Applied by the pricer.
/// credit_index : MarketIndex or str, optional
///     Borrower survival curve; must be a Credit index. Defaults to no default.
/// recovery : float, optional
///     Recovery fraction in [0, 1]; defaults to 0.4.
/// fixing_lag : int, optional
///     Nonnegative business days before reset; defaults to zero.
/// index_tenor : Period or str, optional
///     Positive observation tenor, independent of payments and resets;
///     defaults to the index's metadata frequency.
/// calendar : Calendar or str, optional
///     Payment/fixing calendar; defaults to a null calendar.
/// business_day_convention : BusinessDayConvention or str, optional
///     Payment adjustment; defaults to Unadjusted. Accrual dates stay fixed.
/// amortization_rate : float, optional
///     Optional initial annual all-in decimal rate for principal construction.
///     Blank uses the first fixed coupon, or resolves the first floating
///     observation during build_using. French valuation re-amortizes at resets.
/// first_coupon_date : Date, datetime.date or str, optional
///     Ends the first coupon, allowing a short or long initial period.
/// next_to_last_coupon_date : Date, datetime.date or str, optional
///     Starts the final coupon, allowing a short or long final period.
/// date_generation_rule : DateGenerationRule or str, optional
///     Backward aligns to maturity for a first stub; Forward aligns to origination.
/// end_of_month : bool, optional
///     Preserves month-end alignment of regular accrual boundaries.
///
/// Raises
/// ------
/// QuantSupportError
///     If contractual terms are invalid, or
///     coupon lists are empty/oversized or resets do not align with accrual dates.
#[pyclass(module = "quantsupport", extends = Instrument, subclass, dict, unsendable, from_py_object)]
#[derive(Clone)]
pub struct Loan {
    /// Native contractual cashflows and prepayment/credit terms used in valuation.
    inner: QsLoan<Recorded>,
    principal: f64,
    payment_currency: QsCurrency,
    builder: MakeLoan<Recorded>,
    prepayment: PrepaymentModelConfiguration,
    construction_parameters: serde_json::Value,
}

impl Loan {
    /// Wrap the actual accepted leg without pricing or regenerating its dates.
    /// The schedule conventions only serve serialization and subsequent overrides.
    pub fn from_issued(
        loan: &QsLoan,
        mut schedule: LoanSchedule,
    ) -> PyResult<PyClassInitializer<Self>> {
        let mut payments = loan
            .contractual_leg()
            .linear_coupons_from(0)
            .map(|(_, coupon)| coupon);
        let first = payments.next().ok_or_else(|| {
            crate::common::errors::invalid_value("Issued loan has no interest payments")
        })?;
        let last = payments.last().unwrap_or(first);
        if schedule.first_coupon_tenor.take().is_some() {
            schedule.first_coupon_date = Some(first.accrual_end_date());
        }
        if schedule.next_to_last_coupon_tenor.take().is_some() {
            schedule.next_to_last_coupon_date = Some(last.accrual_start_date());
        }
        // Preserve the actual number of introductory payments. The last
        // template repeats, including when a loan floats from its first coupon.
        let template_count = loan
            .coupon_rate_observations()
            .iter()
            .position(Option::is_some)
            .map_or(1, |offset| offset + 1);
        let coupons = loan
            .contractual_leg()
            .cashflows()
            .iter()
            .filter_map(|flow| match flow {
                CashflowType::FixedRateCoupon(fixed) => Some(CashflowType::fixed(
                    fixed.rate().rate(),
                    fixed.rate().day_counter(),
                )),
                CashflowType::FloatingRateCoupon(_) => Some(flow.clone()),
                _ => None,
            })
            .take(template_count)
            .collect::<Vec<_>>();
        let prepayment = loan
            .prepayment_model()
            .configuration()
            .cloned()
            .ok_or_else(|| {
                crate::common::errors::invalid_value("Issued loan has no portable prepayment model")
            })?;
        Self::from_terms(
            loan.identifier(),
            first.accrual_start_date(),
            last.accrual_end_date(),
            loan.notional(),
            &coupons,
            loan.currency(),
            loan.repayment_structure().cloned(),
            Some(prepayment),
            loan.credit_curve_index().cloned(),
            Some(loan.recovery_fraction()),
            loan.initial_amortization_rate(),
            schedule,
            None,
            Some(loan),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn from_terms(
        identifier: String,
        start_date: Date,
        maturity_date: Date,
        notional: f64,
        coupons: &[CashflowType<f64>],
        currency: QsCurrency,
        repayment: Option<LoanRepaymentStructure>,
        prepayment: Option<PrepaymentModelConfiguration>,
        credit_index: Option<MarketIndex>,
        recovery: Option<f64>,
        amortization_rate: Option<f64>,
        schedule: LoanSchedule,
        context: Option<PyRef<'_, PricingContext>>,
        issued: Option<&QsLoan>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let mut construction_parameters = serde_json::json!({
            "identifier": identifier, "start_date": start_date, "maturity_date": maturity_date,
            "notional": notional, "coupons": coupons.iter().map(coupon_specification).collect::<PyResult<Vec<_>>>()?,
            "currency": currency, "repayment": repayment,
            "payment_frequency": schedule.payment_frequency, "fixing_frequency": schedule.fixing_frequency,
            "prepayment": prepayment, "credit_index": credit_index,
            "recovery": recovery, "fixing_lag": schedule.fixing_lag, "index_tenor": schedule.index_tenor,
            "calendar": schedule.calendar, "business_day_convention": schedule.business_day_convention,
            "amortization_rate": amortization_rate,
            "date_generation_rule": schedule.date_generation_rule, "end_of_month": schedule.end_of_month,
            "first_coupon_date": schedule.first_coupon_date, "next_to_last_coupon_date": schedule.next_to_last_coupon_date,
        });
        let mut builder = MakeLoan::default()
            .with_identifier(identifier.clone())
            .with_start_date(start_date)
            .with_maturity_date(maturity_date)
            .with_notional(notional)
            .with_coupons(coupons.iter().map(|coupon| coupon.clone().into()).collect())
            .with_currency(currency);
        if let Some(value) = repayment {
            builder = builder.with_repayment_structure(value);
        }
        builder = schedule.apply(builder);
        let prepayment = prepayment.unwrap_or_default();
        builder = builder.with_prepayment_configuration(prepayment.clone());
        if let Some(value) = credit_index {
            builder = builder.with_credit_curve_index(value);
        }
        if let Some(value) = recovery {
            builder = builder.with_recovery_fraction(value);
        }
        if let Some(value) = amortization_rate {
            builder = builder.with_initial_amortization_rate(value);
        }
        let inner = match (issued, context) {
            (Some(loan), _) => {
                let recorded_model = prepayment
                    .map_parameters(|_, rate| Recorded::scalar(rate))
                    .map_err(qs_err)?;
                loan.clone()
                    .into_scalar(Arc::new(recorded_model))
                    .map_err(qs_err)?
            }
            (None, Some(context)) => builder
                .build_using(&context.market_view()?)
                .map_err(qs_err)?,
            (None, None) if !builder.is_resolved() => {
                return Err(qs_err(QSError::UnresolvedProductErr(
                    "Loan needs an initial floating coupon observation for amortization. Supply amortization_rate, set the first coupon fixing, or use MakeLoan(...).build_using(context) with an active PricingContext".into(),
                )));
            }
            (None, None) => builder.build().map_err(qs_err)?,
        };
        construction_parameters["amortization_rate"] =
            serde_json::json!(inner.initial_amortization_rate());
        if let Some(rate) = inner.initial_amortization_rate() {
            builder = builder.with_initial_amortization_rate(rate);
        }
        Ok(
            PyClassInitializer::from(Instrument::new(identifier)).add_subclass(Self {
                inner,
                principal: notional,
                prepayment,
                payment_currency: currency,
                builder,
                construction_parameters,
            }),
        )
    }

    /// Preserve the contractual prepayment rule when converting a position to numeric paths.
    pub fn build_numeric_trade(&self, position: &Trade) -> PyResult<LoanTrade<f64>> {
        self.build_native_loan_trade(position)?
            .into_scalar(Arc::new(self.prepayment.clone()))
            .map_err(qs_err)
    }

    /// Builds a native position, rebuilding principal for a notional override.
    ///
    /// Reuses the original loan otherwise. Execution date and side come from
    /// the Python trade; the Python instrument remains unchanged.
    ///
    /// # Errors
    /// Propagates invalid overridden principal or contractual construction terms.
    pub fn build_native_loan_trade(&self, position: &Trade) -> PyResult<LoanTrade<Recorded>> {
        let loan = match position.notional() {
            Some(notional) if notional != self.inner.notional() => self
                .builder
                .clone()
                .with_notional(notional)
                .build()
                .map_err(qs_err)?,
            _ => self.inner.clone(),
        };
        Ok(LoanTrade::new(
            loan,
            position.trade_date()?,
            position.side(),
        ))
    }
}

#[pymethods]
impl Loan {
    /// Constructs and validates the loan using the documented builder defaults.
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (identifier, start_date, maturity_date, notional, coupons, currency,
        repayment = None, payment_frequency = None, fixing_frequency = None,
        prepayment = None, credit_index = None, recovery = None,
        fixing_lag = None, index_tenor = None, calendar = None, business_day_convention = None,
        amortization_rate = None, context = None, date_generation_rule = None, end_of_month = None,
        first_coupon_date = None, next_to_last_coupon_date = None))]
    fn new(
        identifier: String,
        start_date: &Bound<'_, PyAny>,
        maturity_date: &Bound<'_, PyAny>,
        notional: f64,
        coupons: &Bound<'_, PyAny>,
        currency: &Bound<'_, PyAny>,
        repayment: Option<&Bound<'_, PyAny>>,
        payment_frequency: Option<&Bound<'_, PyAny>>,
        fixing_frequency: Option<&Bound<'_, PyAny>>,
        prepayment: Option<&Bound<'_, PyAny>>,
        credit_index: Option<&Bound<'_, PyAny>>,
        recovery: Option<f64>,
        fixing_lag: Option<i32>,
        index_tenor: Option<&Bound<'_, PyAny>>,
        calendar: Option<&Bound<'_, PyAny>>,
        business_day_convention: Option<&Bound<'_, PyAny>>,
        amortization_rate: Option<f64>,
        context: Option<PyRef<'_, PricingContext>>,
        date_generation_rule: Option<&Bound<'_, PyAny>>,
        end_of_month: Option<bool>,
        first_coupon_date: Option<&Bound<'_, PyAny>>,
        next_to_last_coupon_date: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let coupons = extract_coupons(coupons, "Loan.coupons")?;
        let start_date = extract_date(start_date)?;
        let maturity_date = extract_date(maturity_date)?;
        let currency = extract_currency(currency)?;
        let repayment = repayment
            .map(loan_terms::LoanRepaymentStructure::extract_native_terms)
            .transpose()?;
        let payment_frequency = payment_frequency.map(extract_frequency).transpose()?;
        let fixing_frequency = fixing_frequency.map(extract_frequency).transpose()?;
        let prepayment = prepayment
            .map(loan_terms::PrepaymentModelConfiguration::extract_native_terms)
            .transpose()?;
        let credit_index = credit_index.map(extract_market_index).transpose()?;
        let index_tenor = index_tenor.map(extract_period).transpose()?;
        let calendar = calendar.map(extract_calendar).transpose()?;
        let business_day_convention = business_day_convention
            .map(extract_business_day_convention)
            .transpose()?;
        let date_generation_rule = date_generation_rule
            .map(extract_date_generation_rule)
            .transpose()?;
        let first_coupon_date = first_coupon_date.map(extract_date).transpose()?;
        let next_to_last_coupon_date = next_to_last_coupon_date.map(extract_date).transpose()?;
        let schedule = LoanSchedule {
            payment_frequency,
            fixing_frequency,
            fixing_lag,
            index_tenor,
            calendar,
            business_day_convention,
            date_generation_rule,
            end_of_month,
            first_coupon_date,
            next_to_last_coupon_date,
            ..LoanSchedule::default()
        };
        Self::from_terms(
            identifier,
            start_date,
            maturity_date,
            notional,
            &coupons,
            currency,
            repayment,
            prepayment,
            credit_index,
            recovery,
            amortization_rate,
            schedule,
            context,
            None,
        )
    }

    /// Returns unique coupon index observations as a pandas DataFrame.
    ///
    /// Columns are ``market_index``, ``fixing_date``, ``start_date``, and
    /// ``end_date``; dates have pandas datetime dtypes, with NaT for missing dates.
    /// Rows retain contractual reset order
    /// and are deduplicated by index/fixing date. A fixed loan has no rows.
    /// This lists contractual resets; the pricer determines which past fixings
    /// are required to replay the loan from origination.
    fn coupon_fixing_requests<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let loan = &self.inner;
        let mut seen = HashSet::new();
        let requests: Vec<_> = loan
            .coupon_rate_observations()
            .iter()
            .flatten()
            .filter(|request| seen.insert((request.market_index(), request.fixing_date())))
            .collect();
        let market_index: Vec<_> = requests
            .iter()
            .map(|request| request.market_index().to_string())
            .collect();
        let fixing_date: Vec<_> = requests
            .iter()
            .map(|request| request.fixing_date().to_string())
            .collect();
        let start_date: Vec<_> = requests
            .iter()
            .map(|request| request.start_date().map(|date| date.to_string()))
            .collect();
        let end_date: Vec<_> = requests
            .iter()
            .map(|request| request.end_date().map(|date| date.to_string()))
            .collect();
        dataframe(
            py,
            &[
                ("market_index", market_index.into_pyobject(py)?.into_any()),
                (
                    "fixing_date",
                    datetime_column(py, fixing_date.into_pyobject(py)?.into_any())?,
                ),
                (
                    "start_date",
                    datetime_column(py, start_date.into_pyobject(py)?.into_any())?,
                ),
                (
                    "end_date",
                    datetime_column(py, end_date.into_pyobject(py)?.into_any())?,
                ),
            ],
        )
    }

    /// Constructs a loan from keyword-compatible construction parameters.
    ///
    /// Accepts the representation returned by ``to_dict()`` and preserves Python
    /// subclasses. Validation and defaults are the same as the constructor.
    #[classmethod]
    fn from_dict<'py>(
        cls: &Bound<'py, PyType>,
        obj: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        cls.call(
            (),
            Some(crate::common::conversion::expect_dict(
                obj,
                "Loan.from_dict",
            )?),
        )
    }

    /// Returns JSON-compatible construction parameters for ``from_dict()``.
    ///
    /// Includes optional settings as supplied, which may be ``None`` when a
    /// builder default was used. Contains no projected cashflows, market state,
    /// or trade terms; it does not expose the resolved default principal schedule.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pythonize::pythonize(py, &self.construction_parameters).map_err(qs_err)
    }

    /// Original principal advanced under the contract.
    #[getter]
    fn notional(&self) -> f64 {
        self.principal
    }

    /// Contractual principal after payments on as_of settle, without pricing.
    /// Ignores prepayment, default and trade overrides. Zero before origination
    /// and after final principal repayment.
    fn contractual_principal(&self, as_of: &Bound<'_, PyAny>) -> PyResult<f64> {
        self.inner
            .contractual_principal(extract_date(as_of)?)
            .map_err(qs_err)
    }

    /// Native payment currency.
    #[getter]
    fn currency(&self) -> Currency {
        self.payment_currency.into()
    }

    /// Reads a serialized construction parameter by name.
    ///
    /// Optional parameters remain ``None`` when omitted at construction.
    /// Raises ``AttributeError`` for names outside the construction schema.
    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let terms = self.to_dict(py)?;
        terms.cast::<PyDict>()?.get_item(name)?.ok_or_else(|| {
            pyo3::exceptions::PyAttributeError::new_err(format!("Loan has no attribute '{name}'"))
        })
    }
}

impl_dict_protocol!(Loan);
