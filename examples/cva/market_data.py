"""Load the exposure and credit adjustment inputs.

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
    credit_curves: list[qs.CreditCurveConfiguration]
    volatility_surfaces: list[qs.VolatilitySurfaceConfiguration]
    csa_policy: qs.SingleCurveCSADiscountPolicy


def load_market() -> MarketInputs:
    """Load shared USD/SOFR inputs and this example's illustrative CDS market."""
    quotes = json.loads((MARKET_DATA / "quotes.json").read_text(encoding="utf-8"))
    credit_quotes = read_configuration("cva", "credit_quotes.json")
    if quotes["reference_date"] != credit_quotes["reference_date"]:
        raise ValueError("Rate and credit quotes must share a reference date")
    quotes["quotes"].extend(credit_quotes["quotes"])
    return MarketInputs(
        quotes=qs.QuoteStore.from_dict(quotes),
        curves=qs.CurveConfiguration.from_dict_list(
            json.loads(
                (MARKET_DATA / "curve_specs.json").read_text(encoding="utf-8")
            )
        ),
        credit_curves=qs.CreditCurveConfiguration.from_dict_list(
            read_configuration("cva", "credit_curves.json")
        ),
        volatility_surfaces=qs.VolatilitySurfaceConfiguration.from_dict_list(
            json.loads((MARKET_DATA / "vol_specs.json").read_text(encoding="utf-8"))
        ),
        csa_policy=qs.SingleCurveCSADiscountPolicy(
            qs.Currency.USD, qs.MarketIndex.SOFR
        ),
    )


def read_configuration(scope: str, filename: str) -> dict:
    """Read an editable JSON configuration from one example folder."""
    return json.loads(
        (EXAMPLES / scope / "data" / filename).read_text(encoding="utf-8")
    )
