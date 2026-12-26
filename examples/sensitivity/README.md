# Sensitivity and portfolio requests

For curve-risk transformations, run the self-contained
[risk_reprojection.py](risk_reprojection.py) example:

```sh
python examples/sensitivity/risk_reprojection.py
```

It bootstraps a €STR curve from deposits and reports one EUR swap's risk
against deposit rates, implied par OIS rates and continuously compounded
zero rates. Each `RiskContext` retains a snapshot of the same market, so
the swap has the same NPV under all three choices of risk factors.

The script moves each deposit rate by ±0.1 bp and observes how the OIS and
zero rates change. Applying the chain rule to each set of sensitivities
must recover the original deposit PV01s within EUR 0.00001 per basis point.

Start with [How a portfolio works](portfolio.ipynb) for a step-by-step
introduction to `qs.Portfolio`. It builds a deposit and two opposing swap
positions, explains the context and request lifecycle, and checks the aggregate
PV, risk and payment reports against individual trades. It also demonstrates
position size overrides, repeated members, common pricing currency and
unsupported requests. All market inputs are defined inline.

The risk study combines a swap, bond and caplet, aggregates their quote
sensitivities and compares linear P&L with scenario revaluation.

| Example | Financial question | Library concepts |
| --- | --- | --- |
| [portfolio.ipynb](portfolio.ipynb) | How does `qs.Portfolio` turn trades into aggregate results? | Instruments versus positions, context lifecycle, standard results, side and size overrides, PV/risk/payment reconciliation, repeated members, request and currency rules |
| [portfolio_risk.ipynb](portfolio_risk.ipynb) | How do I aggregate position values and risk and check the result against a market move? | Shared context, product-specific requests, labelled aggregation, signed DV01/vega, AAD, central differences, stress P&L, cashflow reports |
| [portfolio_aggregation.ipynb](portfolio_aggregation.ipynb) | How do I use `qs.Portfolio` while retaining coupon terms and fixing indices? | Standard results, weighted fixed rates/floating spreads, distinct SOFR/TermSOFR3m curves, pay/receive groups, payment-date interest/capital, numeric risk aggregation |

Run the introduction in a fresh kernel from the repository root with a binding
built from this checkout:

```bash
python examples/run_notebooks.py sensitivity/portfolio.ipynb
```

For the more detailed coupon study, open the aggregation notebook and run its
cells in order, or use:

```bash
python examples/run_notebooks.py sensitivity/portfolio_aggregation.ipynb
```

It creates an illustrative market directly from editable zero-rate pillars;
there are no downloaded market inputs. `POSITIONS` contains two deposits,
three receive-fixed swaps and one short swap, all in USD. The default deposit
coupons combine to 400,000 at **5.5%**, and paid SOFR coupons to -400,000 at
a **25 bp** spread. TermSOFR3m coupons stay separate at their own index, and the
short swap keeps its opposing coupon directions.

The notebook checks PV, every raw sensitivity and payment totals against
independent position evaluations, then displays positions, position PVs, detailed
cashflows, the interest/capital summary and sensitivities. It also plots interest
and principal payments separately. Set `EXPORT_CSV = True` in its final code
cell to export five tables, including `cashflows.csv`. Edit notionals, rates or
spreads in `POSITIONS` to explore weighting; changes to the book's structure may
require adapting the demonstration assertions. The summary uses payment dates,
without accrual NII allocation. Built-in pricers differentiate one trade at a time.
Sensitivities are raw derivatives per unit zero-rate input; multiply by `0.0001`
to estimate a +1 bp PV change for these decimal-rate pillars.

The mixed portfolio risk notebook loads its inputs from
[market_data.py](market_data.py). It first reconciles the portfolio PV and
every sensitivity with the sum of the individual trades. It then moves
rates and volatilities separately and checks the corresponding central
differences. The swap and bond cashflows already include their payment signs.
Discounting them by trade checks each PV. A +100 bp rate shock shows how
much the full revaluation differs from the first-order estimate.

Follow the [shared setup](../README.md#install-and-run). Run this scope from the
repository root with:

```bash
python examples/run_notebooks.py sensitivity/portfolio_risk.ipynb
```

For contract-level analytics, see [valuation](../valuation/README.md). For
legal netting and future exposure, see [CVA/XVA](../cva/README.md).
