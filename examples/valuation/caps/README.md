# Cap and caplet valuation

| Notebook | Workflow |
| --- | --- |
| [caps_and_caplets.ipynb](caps_and_caplets.ipynb) | Black prices for a SOFR caplet and quarterly cap strip, with curve/volatility risk |

The local [market_data.py](market_data.py) loads illustrative 2026-02-24
USD/SOFR curves and the Black caplet surface from the local
[market snapshot](../../data/hullwhite).
Rates and absolute strikes are decimals, so `0.045` means 4.5%. Multiply
rate derivatives by `1e-4` for a +1 bp move and Black volatility derivatives
by `0.01` for a +1 volatility point move.

The notebook independently implements the Black formula with `math.erf`,
checks caplet/floorlet parity, and reconstructs the cap from eight explicitly
dated caplets. Each caplet uses a single period forward inferred from
discount factors. Time to expiry and interest accrual both use Actual/360.

Follow the [shared setup](../../README.md#install-and-run), then run this product
folder from the repository root:

```bash
python examples/run_notebooks.py valuation/caps
```

Return to the [valuation catalog](../README.md).
