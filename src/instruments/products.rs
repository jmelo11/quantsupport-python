//! Python instrument specifications, built with explicit position metadata.

use pyo3::{prelude::*, types::PyType};

// Contract terms use the same read-only property convention for every product.
macro_rules! contract_getters {
    ($class:ty, $this:ident, $py:ident; $( $field:ident : $ty:ty => $value:expr; )*) => {
        #[pymethods]
        impl $class {
            $(
                #[doc = concat!("Read-only contractual `", stringify!($field), "` input. Collections are returned as copies.")]
                #[getter]
                fn $field(&self, $py: Python<'_>) -> $ty {
                    let $this = self;
                    let _ = &$py;
                    $value
                }
            )*
        }
    };
}

mod callable_bonds;
mod credit;
mod cross_currency;
mod equity;
mod fixed_income;
mod fx;
mod rate_options;
mod rates;

pub use callable_bonds::{CallScheduleEntry, SteppedCouponBond};
pub use credit::CreditDefaultSwapPy;
pub use cross_currency::{CrossCurrencySwap, FixFloatCrossCurrencySwap};
pub use equity::{EquityForward, EquityOption};
pub use fixed_income::{FixedRateBond, FixedRateDeposit, FloatingRateNote};
pub use fx::{FxForwardPy, FxOptionPy};
pub use rate_options::{CapFloorPy, CapletFloorletPy, EuropeanSwaption};
pub use rates::{BasisSwap, RateFuturesPy, Swap};

macro_rules! product_dict_constructors {
    ($($name:ty),+ $(,)?) => {
        $(
            #[pymethods]
            impl $name {
                /// Builds a product using the same fields and defaults as its constructor.
                #[classmethod]
                fn from_dict<'py>(
                    cls: &Bound<'py, PyType>,
                    obj: &Bound<'py, PyAny>,
                ) -> PyResult<Bound<'py, PyAny>> {
                    cls.call((), Some(crate::common::conversion::expect_dict(obj, &format!("{}.from_dict", cls.name()?))?))
                }


            }
        )+
    };
}

product_dict_constructors!(
    EuropeanSwaption,
    EquityForward,
    Swap,
    CrossCurrencySwap,
    BasisSwap,
    FixFloatCrossCurrencySwap,
    FixedRateBond,
    SteppedCouponBond,
    FloatingRateNote,
    FixedRateDeposit,
    FxForwardPy,
    FxOptionPy,
    EquityOption,
    CreditDefaultSwapPy,
    CapFloorPy,
    CapletFloorletPy,
    RateFuturesPy,
);

crate::common::representation::impl_dict_protocol!(
    Swap,
    CrossCurrencySwap,
    BasisSwap,
    FixFloatCrossCurrencySwap,
    CallScheduleEntry,
    FixedRateBond,
    SteppedCouponBond,
    FloatingRateNote,
    FixedRateDeposit,
    FxForwardPy,
    FxOptionPy,
    EquityOption,
    CreditDefaultSwapPy,
    CapFloorPy,
    CapletFloorletPy,
    RateFuturesPy,
    EquityForward,
    EuropeanSwaption
);
