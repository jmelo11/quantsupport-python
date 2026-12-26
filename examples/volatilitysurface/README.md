# Volatility surfaces

The volatility study inspects a curve and Black surface, then isolates the
rate and volatility drivers of swap and caplet value.

| Example | Financial question | Library concepts |
| --- | --- | --- |
| [curves_and_volatility.ipynb](curves_and_volatility.ipynb) | How do separate rate and volatility shocks affect a swap and a caplet? | Curve/surface configuration, forwards, smiles, Black-vol units, quote scenarios, full revaluation |

The notebook imports its local [market_data.py](market_data.py) directly.

The notebook checks the two-year volatility at a 4% strike by interpolating
between the 3.5% and 4.5% quotes. Raising rate quotes by 10 bp leaves
quoted volatility unchanged. Raising each Black volatility by one point
increases the caplet value while leaving the five-year discount factor
and swap PV unchanged.

Follow the [shared setup](../README.md#install-and-run). Run this scope from the
repository root with:

```bash
python examples/run_notebooks.py volatilitysurface/curves_and_volatility.ipynb
```

For curve construction alone, see [bootstrap](../bootstrap/README.md). For
calibrating a short-rate model from this surface, see [Hull–White](../hullwhite/README.md).
