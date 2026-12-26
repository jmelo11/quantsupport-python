# Hull–White simulations

The simulation study calibrates a Gaussian short-rate model, generates paths
and examines their distribution and sampling precision.

| Example | Financial question | Library concepts |
| --- | --- | --- |
| [simulations.ipynb](simulations.ipynb) | How do I generate rate paths and obtain distributions and sampling statistics? | SimulationConfiguration, calibration, horizon/grid, seed/path count, Simulation.paths and dates |

[data/simulation.json](data/simulation.json) contains the model assignment,
calibration source, and path-generation settings explained in the notebook.

The study reports calibration diagnostics and distinguishes Black quote
volatility from absolute model sigma. It checks repeated seeds and compares
sample means and variances with analytical values on monthly and annual
grids. The first annual step spans two changes in calibrated volatility.
The generator uses exact Gaussian transitions with positive mean reversion.
Exported numerical paths carry no sensitivities to the calibration quotes.

The notebook imports its local [market_data.py](market_data.py) directly.

Follow the [shared setup](../README.md#install-and-run). Run this scope from the
repository root with:

```bash
python examples/run_notebooks.py hullwhite/simulations.ipynb
```

Next: [future portfolio exposure and XVA](../cva/README.md).
