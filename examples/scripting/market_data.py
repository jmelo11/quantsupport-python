"""Load the scripted caplet and amortizing note inputs.

The examples use the illustrative USD SOFR market of 24 February 2026.
Paths are relative to this module so the data can be loaded from any directory.
"""

import json
from dataclasses import dataclass
from pathlib import Path

import quantsupport as qs

EXAMPLES = Path(__file__).resolve().parents[1]
MARKET_DATA = EXAMPLES / "data" / "hullwhite"


@dataclass
class MarketInputs:
    """Quotes, instrument conventions and collateral policy for the pricing context."""

    quotes: qs.QuoteStore
    curves: list[qs.CurveConfiguration]
    volatility_surfaces: list[qs.VolatilitySurfaceConfiguration]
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
        volatility_surfaces=qs.VolatilitySurfaceConfiguration.from_dict_list(
            json.loads((MARKET_DATA / "vol_specs.json").read_text(encoding="utf-8"))
        ),
        csa_policy=qs.SingleCurveCSADiscountPolicy(
            qs.Currency.USD, qs.MarketIndex.SOFR
        ),
    )


def load_pricers(filename: str) -> list[qs.PricerConfiguration]:
    """Load the selected bond engine and its calibrated rate-model assignment."""
    return qs.PricerConfiguration.from_dict_list(
        json.loads(
            (EXAMPLES / "valuation" / "bonds" / "data" / filename).read_text(
                encoding="utf-8"
            )
        )
    )
