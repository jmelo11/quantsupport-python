# Bootstrap

This example constructs discount factors and forwards from deposit and
OIS quotes, then checks deposit repricing and the forward-rate identity.

| Example | Financial question | Library concepts |
| --- | --- | --- |
| [curves.ipynb](curves.ipynb) | How do deposit/OIS quotes become discount factors and forward rates? | QuoteStore, CurveConfiguration, MarketIndex, context lifecycle, nodes and pillars |

The notebook imports its local [market_data.py](market_data.py) directly.

The notebook reprices the one-day deposit and recovers a simple forward
from two discount factors. The zero-rate table distinguishes continuously
compounded zero rates from par OIS quotes. Discount factors decrease over
intervals with positive forward rates and can rise when forwards are negative.

Follow the [shared setup](../README.md#install-and-run), then open the notebook
in a fresh kernel. Run this scope from the repository root with:

```bash
python examples/run_notebooks.py bootstrap/curves.ipynb
```

Next: [valuation](../valuation/README.md) or [volatility surfaces](../volatilitysurface/README.md).
