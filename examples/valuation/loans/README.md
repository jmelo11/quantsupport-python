# Mortgage valuation

[Value a residential mortgage](loans.ipynb) follows a EUR 250,000 loan
from origination to maturity. Use the pricing context to request the
lender's cash flows, par lending terms, present value and market risk.

The notebook covers French, bullet and balloon repayment, annual EURIBOR
resets, an introductory fixed period and coupon bounds. It also shows how
to apply a funding spread, run market scenarios and include prepayment,
refinancing incentives or borrower default.

The [local market loader](market_data.py) reads the illustrative
[EUR inputs](../../data/loans) for 24 February 2026. The lender discounts
receipts on €STR or a selected funding curve. The floating coupon uses
EURIBOR 12M and the borrower survival curve uses illustrative CDS quotes.
Coupon bounds apply to projected rates and exclude option time value.

Follow the [shared setup](../../README.md#install-and-run) and run the
notebook from the repository root.

```bash
python examples/run_notebooks.py valuation/loans
```

Return to the [valuation catalog](../README.md).
