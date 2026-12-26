# Swap valuation

Start with the five-year USD swap, then use the same pricing workflow to
quote other maturities or handle payments in a second currency.

| Notebook | What you will do |
| --- | --- |
| [tour.ipynb](tour.ipynb) | Define the contract and trade side, then read the USD value, signed payments and quote sensitivities |
| [par_swap.ipynb](par_swap.ipynb) | Request the par fixed coupon and build a table of quotes from one to ten years |
| [currency_conversion.ipynb](currency_conversion.ipynb) | Value an ICP swap under USD collateral and read its CLP payment schedule |

The local [market_data.py](market_data.py) loads illustrative USD/SOFR inputs
from the [rate snapshot](../../data/hullwhite) and USD/CLP inputs from
the [bootstrap snapshot](../../data/bootstrap).

Use `Request.FairRate(0)` for the fixed leg of these swaps. The rate is a
decimal, so a coupon of `0.04` means 4%. For the CLP swap, `result.price`
is already in USD and `result.cashflows` retains the payment currency.

Follow the [shared setup](../../README.md#install-and-run) and run the following command
from the repository root.

```bash
python examples/run_notebooks.py valuation/swaps
```

Return to the [valuation catalog](../README.md).
