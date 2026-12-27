# Cap and caplet valuation

Use [caps_and_caplets.ipynb](caps_and_caplets.ipynb) to price a quarter of
SOFR protection and a two-year cap with quarterly payments. The notebook
shows how to set fixing and payment dates, look up forward rates and Black
volatilities, and request premiums and quote sensitivities.

The local [market_data.py](market_data.py) loads the illustrative SOFR curve
and Black caplet surface dated 24 February 2026 from the
[market snapshot](../../data/hullwhite).

Rates and absolute strikes are decimals, so `0.045` means 4.5%. Multiply
rate derivatives by `0.0001` for a +1 bp move and Black volatility
derivatives by `0.01` for a +1 volatility point move.

Follow the [shared setup](../../README.md#install-and-run) and run the following command
from the repository root.

```bash
python examples/run_notebooks.py valuation/caps
```

Return to the [valuation catalog](../README.md).
