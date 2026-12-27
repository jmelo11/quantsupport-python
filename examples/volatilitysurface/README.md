# Volatility surfaces

Use [curves_and_volatility.ipynb](curves_and_volatility.ipynb) to inspect
the SOFR curve, plot Black volatility smiles and revalue a receive-fixed
swap and a caplet under two separate market moves.

The local [market_data.py](market_data.py) supplies the quote store and
the curve and surface configurations. The notebook uses `Shock.exact` for
individual rate quotes and one `Shock` for the whole family of caplet
volatilities. The resulting table and chart show the USD profit or loss
when rates rise by 10 bp or Black volatilities rise by one percentage point.

Follow the [shared setup](../README.md#install-and-run) and run the following command
from the repository root.

```bash
python examples/run_notebooks.py volatilitysurface/curves_and_volatility.ipynb
```

For curve construction alone, see [bootstrap](../bootstrap/README.md). For
calibrating a short-rate model from this surface, see [Hull–White](../hullwhite/README.md).
