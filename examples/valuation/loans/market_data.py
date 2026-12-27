"""Load the EUR discount, projection and borrower credit inputs for the mortgage.

The examples use the illustrative market of 24 February 2026.
Paths are relative to this module so the data can be loaded from any directory.
"""

import json
from dataclasses import dataclass
from pathlib import Path

import quantsupport as qs


@dataclass
class LoanMarketInputs:
    quotes: qs.QuoteStore
    curves: list[qs.CurveConfiguration]
    credit_curves: list[qs.CreditCurveConfiguration]
    csa_policy: qs.SingleCurveCSADiscountPolicy


def load_loan_market() -> LoanMarketInputs:
    """Read EUR rates and borrower CDS quotes with their calibration conventions."""
    directory = Path(__file__).resolve().parents[2] / "data" / "loans"
    return LoanMarketInputs(
        quotes=qs.QuoteStore.from_dict(
            json.loads((directory / "loan_quotes.json").read_text(encoding="utf-8"))
        ),
        curves=qs.CurveConfiguration.from_dict_list(
            json.loads((directory / "loan_curves.json").read_text(encoding="utf-8"))
        ),
        credit_curves=qs.CreditCurveConfiguration.from_dict_list(
            json.loads(
                (directory / "loan_credit_curves.json").read_text(encoding="utf-8")
            )
        ),
        csa_policy=qs.SingleCurveCSADiscountPolicy(
            collateral_currency=qs.Currency.EUR,
            collateral_index=qs.MarketIndex.ESTR,
        ),
    )
