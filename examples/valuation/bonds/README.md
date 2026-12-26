# Bond valuation

| Notebook | Workflow |
| --- | --- |
| [Fixed-rate bond](fixed_rate_bond.ipynb) | Enter a clean price and request yield, duration, Z-spread, cash flows and quote sensitivities. |
| [Callable stepped-coupon bond](stepped_coupon_bond.ipynb) | Define amortization, coupon bounds and issuer call windows, then value the position at a quoted OAS and display its market risk. |

Both examples use the illustrative USD market of 24 February 2026.
The local [market data loader](market_data.py) reads SOFR quotes and
the Black caplet volatility surface. Contract terms appear in each notebook.

The callable bond uses the [Hull–White tree configuration](data/bond_tree.json).
The [backward Fourier configuration](data/bond_fourier.json) is also available
through `load_pricers`.

Follow the [shared setup](../../README.md#install-and-run) and run the notebooks
from the repository root.

```bash
python examples/run_notebooks.py valuation/bonds
```

Return to the [valuation catalog](../README.md).
