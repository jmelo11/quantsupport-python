# Portfolio valuation and sensitivities

Use the [shared setup](../README.md#install-and-run) and run the notebooks
from the repository root. Each example uses an illustrative market and can
run independently.

| Notebook | What you will learn |
| --- | --- |
| [How a portfolio works](portfolio.ipynb) | Build a portfolio, set sides and sizes, request results and add a EUR deposit to a USD book. |
| [Coupon and payment aggregation](portfolio_aggregation.ipynb) | Read merged coupons, distinguish fixing indices, plot payments and export the reports. |
| [Quote risk and scenario P&L](portfolio_risk.ipynb) | Identify each trade's risk contribution and revalue a swap, bond and caplet under rate and volatility shocks. |

```bash
python examples/run_notebooks.py sensitivity
```

## Portfolio and payment reports

The first two notebooks define their markets inline. A portfolio reports
PV and sensitivities in the context's base currency. Its payment summary
retains the original currencies and groups amounts by payment date.

In the aggregation example, edit `POSITIONS` to change notionals, coupons
or spreads. The two deposits initially combine into a USD 400,000 coupon
at 5.5%. The receive-fixed swaps pay SOFR on USD 400,000 at a weighted
spread of 25 bp. The pay-fixed swap receives SOFR, so its coupons appear
separately. TermSOFR3m coupons also retain their own fixing index.

Set `EXPORT_CSV = True` in the last code cell to save the positions,
cashflows, payment summary and sensitivities in `portfolio_aggregation_outputs`.

## Market risk and scenarios

The mixed portfolio loads a SOFR curve and Black volatility surface through
[market_data.py](market_data.py). The charts show how much each position
gains or loses for small changes in quotes. The scenario table shows
portfolio P&L after a 100 bp rise in rates, a 50 bp fall in rates or a
one-point rise in Black volatility.

## Report one swap's risk in different rate conventions

The standalone [risk_reprojection.py](risk_reprojection.py) example
bootstraps a €STR curve from two deposits. It reports a receive-fixed
swap's sensitivities to deposit rates, implied par OIS rates and
continuously compounded zero rates. Each `RiskContext` retains a snapshot
of the market and can be used after the original context closes.

```bash
python examples/sensitivity/risk_reprojection.py
```

The last column reports first-order P&L in EUR for a one-basis-point
increase in the rate on that row. Each table uses a different set of
market inputs for the same swap.

For contract details, see [valuation](../valuation/README.md). For
counterparty netting and future exposure, see [CVA/XVA](../cva/README.md).
