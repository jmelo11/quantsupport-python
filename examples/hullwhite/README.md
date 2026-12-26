# Hull–White short-rate simulations

[Simulate SOFR short rates](simulations.ipynb) shows how to generate
risk-neutral paths, select individual observations and explore the
distribution of rates. The example uses an illustrative SOFR curve and
Black caplet volatility surface from 24 February 2026.

## Configure the simulation

[simulation.json](data/simulation.json) sets the mean reversion speed to
0.05 per year and selects at-the-money caplets for calibration. It requests
2,048 paths, seed 42 and monthly observations for five years. Adjust
`n_paths`, `frequency` or `horizon` to explore a different observation grid
or sample size.

## Read the results

Use `context.simulation(qs.MarketIndex.SOFR)` inside a pricing context.

- `calibration_diagnostics()` reports the strike, Black volatility and
  fitted absolute short-rate volatility for each caplet expiry.
- `dates()` lists the observation dates.
- `paths()` returns one row per path and one column per date. The notebook
  plots twelve paths, the mean and percentiles at each date, and a
  histogram of the final rates.

Follow the [shared setup](../README.md#install-and-run) and run the
notebook from the repository root.

```bash
python examples/run_notebooks.py hullwhite/simulations.ipynb
```

Continue with [counterparty exposure](../cva/README.md) or
[scripted payments](../scripting/README.md).
