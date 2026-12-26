# Bootstrapping a discount curve

Use [curves.ipynb](curves.ipynb) to construct a SOFR curve from deposit
and overnight indexed swap quotes. The local [market_data.py](market_data.py)
loads the illustrative quotes and curve configuration.

Inside a `PricingContext`, use `nodes()` to inspect dated discount factors
and `pillars()` to see the market inputs. The notebook then shows how to
value a future payment, obtain a simple three-month forward and display
continuously compounded zero rates for a range of maturities.

Follow the [shared setup](../README.md#install-and-run) and run the following command
from the repository root.

```bash
python examples/run_notebooks.py bootstrap/curves.ipynb
```

Next, explore [valuation](../valuation/README.md) or [volatility surfaces](../volatilitysurface/README.md).
