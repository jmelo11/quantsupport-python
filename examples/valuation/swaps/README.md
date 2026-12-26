# Swap valuation

| Notebook | Workflow |
| --- | --- |
| [tour.ipynb](tour.ipynb) | Market inputs, conventions, contract/position terms, requests and result units |
| [par_swap.ipynb](par_swap.ipynb) | Solve the fixed coupon and reprice at zero PV |
| [currency_conversion.ipynb](currency_conversion.ipynb) | Value CLP payments in USD under USD collateral and reconcile PV |

The local [market_data.py](market_data.py) loads illustrative USD/SOFR inputs
from the local [rate snapshot](../../data/hullwhite) and USD/CLP inputs from
the [bootstrap snapshot](../../data/bootstrap).

The USD swap examples check signed discounted cashflows and the effect of
reversing a position. The par-coupon calculation uses the SOFR calendar
and Modified Following convention for both accrual boundaries and payment
dates. The fixed-leg annuity also predicts the change in PV when the
contract coupon rises by one basis point.

The currency example checks reciprocal FX rates and the cancellation of
principal repayments at maturity. The payment amounts remain in CLP. The
valuation under USD collateral reports the position PV in USD.

Follow the [shared setup](../../README.md#install-and-run), then run this product
folder from the repository root:

```bash
python examples/run_notebooks.py valuation/swaps
```

Return to the [valuation catalog](../README.md).
