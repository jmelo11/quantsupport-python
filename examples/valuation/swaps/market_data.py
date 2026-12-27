"""Load SOFR inputs for USD swaps and the curves for CLP swaps under USD collateral.

The examples use the illustrative market of 24 February 2026.
Paths are relative to this module so the data can be loaded from any directory.
"""

import json
from dataclasses import dataclass
from pathlib import Path

import quantsupport as qs

EXAMPLES = Path(__file__).resolve().parents[2]
MARKET_DATA = EXAMPLES / "data" / "hullwhite"
MULTI_CURRENCY_MARKET_DATA = EXAMPLES / "data" / "bootstrap"


@dataclass
class MarketInputs:
    """Quotes, instrument conventions and collateral policy for the pricing context."""

    quotes: qs.QuoteStore
    curves: list[qs.CurveConfiguration]
    csa_policy: qs.SingleCurveCSADiscountPolicy


def load_market() -> MarketInputs:
    """Load fresh typed inputs from the shared USD/SOFR example data."""
    return MarketInputs(
        quotes=qs.QuoteStore.from_dict(
            json.loads((MARKET_DATA / "quotes.json").read_text(encoding="utf-8"))
        ),
        curves=qs.CurveConfiguration.from_dict_list(
            json.loads(
                (MARKET_DATA / "curve_specs.json").read_text(encoding="utf-8")
            )
        ),
        csa_policy=qs.SingleCurveCSADiscountPolicy(
            qs.Currency.USD, qs.MarketIndex.SOFR
        ),
    )


def load_currency_market() -> MarketInputs:
    """Load USD/CLP curve inputs for the currency-conversion walkthrough."""
    indices = (
        "SOFR",
        "ICP",
        {"Collateral": ["CLP", "USD"]},
    )
    curves = qs.CurveConfiguration.from_dict_list(
        json.loads(
            (MULTI_CURRENCY_MARKET_DATA / "curve_specs.json").read_text(
                encoding="utf-8"
            )
        )
    )
    return MarketInputs(
        quotes=qs.QuoteStore.from_dict(
            json.loads(
                (MULTI_CURRENCY_MARKET_DATA / "quotes.json").read_text(
                    encoding="utf-8"
                )
            )
        ),
        curves=[
            curve for curve in curves if curve.to_dict()["market_index"] in indices
        ],
        csa_policy=qs.SingleCurveCSADiscountPolicy(
            qs.Currency.USD, qs.MarketIndex.SOFR
        ),
    )
