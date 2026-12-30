//! Business-day calendars and adjustments.

use super::Date;
use pyo3::{pyclass, pymethods, Bound, PyAny, PyResult};
use quantsupport::prelude::{
    Calendar as QsCalendar, Chile, ChileMarket, Date as QsDate, ImplCalendar, IsCalendar,
};
use quantsupport::time::calendars::{
    australia::Australia, brazil::Brazil, canada::Canada, china::China, colombia::Colombia,
    denmark::Denmark, japan::Japan, jointcalendar::JointCalendar, newzealand::NewZealand,
    norway::Norway, nullcalendar::NullCalendar, southafrica::SouthAfrica, southkorea::SouthKorea,
    sweden::Sweden, switzerland::Switzerland, target::TARGET, unitedkingdom::UnitedKingdom,
    unitedstates::UnitedStates, weekendsonly::WeekendsOnly,
};

use crate::common::conversion::{
    extract_business_day_convention, extract_date, extract_period, qs_err,
};
use crate::common::enums::{
    AustraliaMarket, BrazilMarket, CanadaMarket, ChinaMarket, JointCalendarRule, NewZealandMarket,
    SouthKoreaMarket, UnitedStatesMarket,
};

/// A business-day calendar.
///
/// Native calendar variants, for example ``Calendar.TARGET``.
///
/// Fixed calendars are typed class attributes. Calendars with market or regional
/// variants accept typed market enums; JointCalendar combines calendars and a rule.
/// The string constructor remains available for loading serialized names.
#[pyclass(module = "quantsupport", name = "Calendar", from_py_object)]
#[derive(Clone)]
pub struct Calendar {
    inner: QsCalendar,
}

impl From<QsCalendar> for Calendar {
    fn from(inner: QsCalendar) -> Self {
        Self { inner }
    }
}

impl From<Calendar> for QsCalendar {
    fn from(value: Calendar) -> Self {
        value.inner
    }
}

#[pymethods]
#[allow(non_snake_case)]
impl Calendar {
    /// Creates the Australia calendar with an optional typed market variant.
    ///
    /// Parameters
    /// ----------
    /// market : AustraliaMarket or None, optional
    ///     Typed market or regional selector; None selects the native default.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn Australia(market: Option<AustraliaMarket>) -> Self {
        Self {
            inner: QsCalendar::Australia(Australia::new(
                market.map(Into::into).unwrap_or_default(),
            )),
        }
    }
    /// Creates the Canada calendar with an optional typed market variant.
    ///
    /// Parameters
    /// ----------
    /// market : CanadaMarket or None, optional
    ///     Typed market or regional selector; None selects the native default.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn Canada(market: Option<CanadaMarket>) -> Self {
        Self {
            inner: QsCalendar::Canada(Canada::new(market.map(Into::into).unwrap_or_default())),
        }
    }
    /// The Switzerland business-day calendar.
    #[classattr]
    fn Switzerland() -> Self {
        Self {
            inner: QsCalendar::Switzerland(Switzerland::default()),
        }
    }
    /// Creates the NewZealand calendar with an optional typed market variant.
    ///
    /// Parameters
    /// ----------
    /// market : NewZealandMarket or None, optional
    ///     Typed market or regional selector; None selects the native default.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn NewZealand(market: Option<NewZealandMarket>) -> Self {
        Self {
            inner: QsCalendar::NewZealand(NewZealand::new(
                market.map(Into::into).unwrap_or_default(),
            )),
        }
    }
    /// The Norway business-day calendar.
    #[classattr]
    fn Norway() -> Self {
        Self {
            inner: QsCalendar::Norway(Norway::default()),
        }
    }
    /// The Sweden business-day calendar.
    #[classattr]
    fn Sweden() -> Self {
        Self {
            inner: QsCalendar::Sweden(Sweden::default()),
        }
    }
    /// The Denmark business-day calendar.
    #[classattr]
    fn Denmark() -> Self {
        Self {
            inner: QsCalendar::Denmark(Denmark::default()),
        }
    }
    /// Creates the SouthKorea calendar with an optional typed market variant.
    ///
    /// Parameters
    /// ----------
    /// market : SouthKoreaMarket or None, optional
    ///     Typed market or regional selector; None selects the native default.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn SouthKorea(market: Option<SouthKoreaMarket>) -> Self {
        Self {
            inner: QsCalendar::SouthKorea(SouthKorea::new(
                market.map(Into::into).unwrap_or_default(),
            )),
        }
    }
    /// The SouthAfrica business-day calendar.
    #[classattr]
    fn SouthAfrica() -> Self {
        Self {
            inner: QsCalendar::SouthAfrica(SouthAfrica::default()),
        }
    }
    /// Creates the China calendar with an optional typed market variant.
    ///
    /// Parameters
    /// ----------
    /// market : ChinaMarket or None, optional
    ///     Typed market or regional selector; None selects the native default.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn China(market: Option<ChinaMarket>) -> Self {
        Self {
            inner: QsCalendar::China(China::new(market.map(Into::into).unwrap_or_default())),
        }
    }
    #[classattr]
    fn NullCalendar() -> Self {
        Self {
            inner: QsCalendar::NullCalendar(NullCalendar::new()),
        }
    }
    #[classattr]
    fn WeekendsOnly() -> Self {
        Self {
            inner: QsCalendar::WeekendsOnly(WeekendsOnly::new()),
        }
    }
    #[classattr]
    fn TARGET() -> Self {
        Self {
            inner: QsCalendar::TARGET(TARGET::new()),
        }
    }
    #[classattr]
    fn UnitedKingdom() -> Self {
        Self {
            inner: QsCalendar::UnitedKingdom(UnitedKingdom::default()),
        }
    }
    #[classattr]
    fn Japan() -> Self {
        Self {
            inner: QsCalendar::Japan(Japan::default()),
        }
    }
    /// Santiago Stock Exchange trading calendar.
    #[classattr]
    fn Chile() -> Self {
        Self {
            inner: QsCalendar::Chile(Chile::default()),
        }
    }

    /// Chilean banking calendar for ICP observations.
    #[classattr]
    fn ChileBanking() -> Self {
        Self {
            inner: QsCalendar::Chile(Chile::new(ChileMarket::Banking)),
        }
    }

    /// Bolsa de Valores de Colombia (BVC) trading calendar.
    #[classattr]
    fn Colombia() -> Self {
        Self {
            inner: QsCalendar::Colombia(Colombia::default()),
        }
    }

    /// United States calendar for the selected market.
    ///
    /// Parameters
    /// ----------
    /// market : UnitedStatesMarket, optional
    ///     Defaults to SOFR.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn UnitedStates(market: Option<UnitedStatesMarket>) -> Self {
        Self {
            inner: QsCalendar::UnitedStates(
                market
                    .map(|market| UnitedStates::new(market.into()))
                    .unwrap_or_default(),
            ),
        }
    }
    /// Brazil calendar for the selected market.
    ///
    /// Parameters
    /// ----------
    /// market : BrazilMarket, optional
    ///     Defaults to Settlement.
    #[staticmethod]
    #[pyo3(signature = (market = None))]
    fn Brazil(market: Option<BrazilMarket>) -> Self {
        Self {
            inner: QsCalendar::Brazil(Brazil::new(
                market.unwrap_or(BrazilMarket::Settlement).into(),
            )),
        }
    }
    /// Combine native calendars.
    ///
    /// Parameters
    /// ----------
    /// calendars : sequence of Calendar
    ///     At least two constituent calendars.
    /// rule : JointCalendarRule, optional
    ///     Defaults to JoinHolidays: every constituent must be open.
    #[staticmethod]
    #[pyo3(signature = (calendars, rule = None))]
    fn JointCalendar(calendars: Vec<Self>, rule: Option<JointCalendarRule>) -> PyResult<Self> {
        Ok(Self {
            inner: QsCalendar::JointCalendar(
                JointCalendar::new(
                    calendars
                        .into_iter()
                        .map(|calendar| calendar.inner)
                        .collect(),
                    rule.unwrap_or(JointCalendarRule::JoinHolidays).into(),
                )
                .map_err(qs_err)?,
            ),
        })
    }

    #[new]
    fn new(name: &str) -> PyResult<Self> {
        Ok(Self {
            inner: QsCalendar::try_from(name.to_string()).map_err(qs_err)?,
        })
    }

    /// Calendar name.
    fn name(&self) -> String {
        self.inner.name()
    }

    /// Whether the date is a business day.
    fn is_business_day(&self, date: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.inner.is_business_day(&extract_date(date)?))
    }

    /// Whether the date is a holiday (including weekends).
    fn is_holiday(&self, date: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.inner.is_holiday(&extract_date(date)?))
    }

    /// Returns a separate calendar with `date` marked as a holiday.
    fn with_added_holiday(&self, date: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut calendar = self.clone();
        calendar.inner.add_holiday(calendar_date(date)?);
        Ok(calendar)
    }

    /// Returns a copy that treats the date as a business day and clears any
    /// previous local closure for that date.
    fn with_removed_holiday(&self, date: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut calendar = self.clone();
        calendar.inner.remove_holiday(calendar_date(date)?);
        Ok(calendar)
    }

    /// A sorted copy of explicitly added holidays.
    #[getter]
    fn added_holidays(&self) -> Vec<Date> {
        let mut dates: Vec<_> = self.inner.added_holidays().into_iter().collect();
        dates.sort_unstable();
        dates.into_iter().map(Date::from).collect()
    }

    /// A sorted copy of explicitly removed holidays.
    #[getter]
    fn removed_holidays(&self) -> Vec<Date> {
        let mut dates: Vec<_> = self.inner.removed_holidays().into_iter().collect();
        dates.sort_unstable();
        dates.into_iter().map(Date::from).collect()
    }

    /// Last business day in the month containing `date`, using Preceding.
    fn end_of_month(&self, date: &Bound<'_, PyAny>) -> PyResult<Date> {
        Ok(Date::from(self.inner.end_of_month(calendar_date(date)?)))
    }

    /// Whether following adjustment of the next day crosses a month boundary.
    fn is_end_of_month(&self, date: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.inner.is_end_of_month(&calendar_date(date)?))
    }

    /// Whether the weekday of `date` is a weekend under this calendar's rule.
    fn is_weekend(&self, date: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.inner.is_weekend(&extract_date(date)?.weekday()))
    }

    /// Adjusts a date to a business day under the given convention
    /// (default `Following`).
    #[pyo3(signature = (date, convention = None))]
    fn adjust(
        &self,
        date: &Bound<'_, PyAny>,
        convention: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Date> {
        let conv = convention
            .map(extract_business_day_convention)
            .transpose()?;
        Ok(Date::from(self.inner.adjust(extract_date(date)?, conv)))
    }

    /// Advances a date by a period, adjusting for business days.
    #[pyo3(signature = (date, period, convention = None, end_of_month = false))]
    fn advance(
        &self,
        date: &Bound<'_, PyAny>,
        period: &Bound<'_, PyAny>,
        convention: Option<&Bound<'_, PyAny>>,
        end_of_month: bool,
    ) -> PyResult<Date> {
        let conv = convention
            .map(extract_business_day_convention)
            .transpose()?;
        Ok(Date::from(
            self.inner
                .advance(
                    extract_date(date)?,
                    extract_period(period)?,
                    conv,
                    end_of_month,
                )
                .map_err(qs_err)?,
        ))
    }

    /// Number of business days between two dates.
    #[pyo3(signature = (from_, to, include_first = true, include_last = false))]
    fn business_days_between(
        &self,
        from_: &Bound<'_, PyAny>,
        to: &Bound<'_, PyAny>,
        include_first: bool,
        include_last: bool,
    ) -> PyResult<i64> {
        Ok(self.inner.business_days_between(
            extract_date(from_)?,
            extract_date(to)?,
            include_first,
            include_last,
        ))
    }

    /// Holidays between two dates.
    #[pyo3(signature = (from_, to, include_weekends = false))]
    fn holiday_list(
        &self,
        from_: &Bound<'_, PyAny>,
        to: &Bound<'_, PyAny>,
        include_weekends: bool,
    ) -> PyResult<Vec<Date>> {
        Ok(self
            .inner
            .holiday_list(extract_date(from_)?, extract_date(to)?, include_weekends)
            .into_iter()
            .map(Date::from)
            .collect())
    }

    /// Business days between two dates.
    fn business_day_list(
        &self,
        from_: &Bound<'_, PyAny>,
        to: &Bound<'_, PyAny>,
    ) -> PyResult<Vec<Date>> {
        Ok(self
            .inner
            .business_day_list(extract_date(from_)?, extract_date(to)?)
            .into_iter()
            .map(Date::from)
            .collect())
    }

    fn __repr__(&self) -> String {
        format!("Calendar('{}')", self.inner.name())
    }
}

pub fn calendar_date(value: &Bound<'_, PyAny>) -> PyResult<QsDate> {
    let date = extract_date(value)?;
    if !(1902..=2198).contains(&date.year()) {
        return Err(crate::common::errors::invalid_value(
            "calendar dates must be in 1902..2198",
        ));
    }
    Ok(date)
}

#[cfg(test)]
mod tests {
    use pyo3::{
        types::{PyAnyMethods, PyDict, PyDictMethods},
        PyResult, Python,
    };
    use quantsupport::time::calendars::{
        brazil::Market as BrMarket, unitedstates::Market as UsMarket,
    };

    use super::{
        qs_err, Australia, Brazil, BrazilMarket, Calendar, Canada, Chile, ChileMarket, China,
        Colombia, Denmark, Japan, JointCalendar, NewZealand, Norway, NullCalendar, QsCalendar,
        SouthAfrica, SouthKorea, Sweden, Switzerland, UnitedKingdom, UnitedStates,
        UnitedStatesMarket, WeekendsOnly, TARGET,
    };

    #[test]
    fn native_calendar_variant_parity() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let class = py.get_type::<Calendar>();
            let calendars = [
                QsCalendar::Australia(Australia::default()),
                QsCalendar::Canada(Canada::default()),
                QsCalendar::Switzerland(Switzerland::default()),
                QsCalendar::NewZealand(NewZealand::default()),
                QsCalendar::Norway(Norway::default()),
                QsCalendar::Sweden(Sweden::default()),
                QsCalendar::Denmark(Denmark::default()),
                QsCalendar::SouthKorea(SouthKorea::default()),
                QsCalendar::SouthAfrica(SouthAfrica::default()),
                QsCalendar::China(China::default()),

                QsCalendar::NullCalendar(NullCalendar::new()),
                QsCalendar::WeekendsOnly(WeekendsOnly::new()),
                QsCalendar::TARGET(TARGET::new()),
                QsCalendar::UnitedKingdom(UnitedKingdom::default()),
                QsCalendar::Japan(Japan::default()),
                QsCalendar::Chile(Chile::default()),
                QsCalendar::Colombia(Colombia::default()),
                QsCalendar::UnitedStates(UnitedStates::default()),
                QsCalendar::Brazil(Brazil::default()),
                QsCalendar::JointCalendar(JointCalendar::new(
                    vec![Calendar::TARGET().inner, Calendar::Japan().inner],
                    quantsupport::time::calendars::jointcalendar::JointCalendarRule::JoinHolidays,
                ).map_err(qs_err)?),
            ];
            for native in calendars {
                let wrapped = match &native {
                    QsCalendar::Australia(_) => class.call_method0("Australia")?,
                    QsCalendar::Canada(_) => class.call_method0("Canada")?,
                    QsCalendar::Switzerland(_) => class.getattr("Switzerland")?,
                    QsCalendar::NewZealand(_) => class.call_method0("NewZealand")?,
                    QsCalendar::Norway(_) => class.getattr("Norway")?,
                    QsCalendar::Sweden(_) => class.getattr("Sweden")?,
                    QsCalendar::Denmark(_) => class.getattr("Denmark")?,
                    QsCalendar::SouthKorea(_) => class.call_method0("SouthKorea")?,
                    QsCalendar::SouthAfrica(_) => class.getattr("SouthAfrica")?,
                    QsCalendar::China(_) => class.call_method0("China")?,

                    QsCalendar::NullCalendar(_) => class.getattr("NullCalendar")?,
                    QsCalendar::WeekendsOnly(_) => class.getattr("WeekendsOnly")?,
                    QsCalendar::TARGET(_) => class.getattr("TARGET")?,
                    QsCalendar::UnitedKingdom(_) => class.getattr("UnitedKingdom")?,
                    QsCalendar::Japan(_) => class.getattr("Japan")?,
                    QsCalendar::Chile(_) => class.getattr("Chile")?,
                    QsCalendar::Colombia(_) => class.getattr("Colombia")?,
                    QsCalendar::UnitedStates(_) => class.call_method0("UnitedStates")?,
                    QsCalendar::Brazil(_) => class.call_method0("Brazil")?,
                    QsCalendar::JointCalendar(_) => {
                        let kwargs = PyDict::new(py);
                        kwargs
                            .set_item("calendars", vec![Calendar::TARGET(), Calendar::Japan()])?;
                        class.call_method("JointCalendar", (), Some(&kwargs))?
                    }
                }
                .extract::<Calendar>()?;
                assert_eq!(wrapped.inner, native);
            }
            let banking = class.getattr("ChileBanking")?.extract::<Calendar>()?;
            assert_eq!(
                banking.inner,
                QsCalendar::Chile(Chile::new(ChileMarket::Banking))
            );
            for market in [
                UsMarket::Settlement,
                UsMarket::LiborImpact,
                UsMarket::NYSE,
                UsMarket::GovernmentBond,
                UsMarket::NERC,
                UsMarket::FederalReserve,
                UsMarket::SOFR,
            ] {
                let selector = py
                    .get_type::<UnitedStatesMarket>()
                    .getattr(format!("{market:?}"))?;
                let kwargs = PyDict::new(py);
                kwargs.set_item("market", selector)?;
                let wrapped = class
                    .call_method("UnitedStates", (), Some(&kwargs))?
                    .extract::<Calendar>()?;
                assert_eq!(
                    wrapped.inner,
                    QsCalendar::UnitedStates(UnitedStates::new(market))
                );
            }
            for market in [BrMarket::Settlement, BrMarket::Exchange] {
                let selector = py
                    .get_type::<BrazilMarket>()
                    .getattr(format!("{market:?}"))?;
                let kwargs = PyDict::new(py);
                kwargs.set_item("market", selector)?;
                let wrapped = class
                    .call_method("Brazil", (), Some(&kwargs))?
                    .extract::<Calendar>()?;
                assert_eq!(wrapped.inner, QsCalendar::Brazil(Brazil::new(market)));
            }
            Ok(())
        })
    }
}
