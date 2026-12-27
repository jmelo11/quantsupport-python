# QuantSupport example notebooks

The fifteen notebooks teach the Python API through practical finance tasks.
Start with the receive-fixed swap to see how to define a contract, record
your position, supply market data and request a valuation. Each notebook
sets up its own inputs, so you can also go straight to the product or
report you need.

Select **Open in Colab** below and choose **Runtime → Run all** in a fresh
Python runtime. The first code cell installs QuantSupport from PyPI. When
a notebook uses companion files, it also downloads the matching release
from GitHub so the market data and pricing library use the same version.
Choose **File → Save a copy in Drive** to keep your edits.

You can also [install and run](#install-and-run) the examples locally or browse the
[published notebooks](https://jmelo11.github.io/quantsupport-python/python/studies/index.html)
with saved tables and charts. The [test suites](#test-suites) cover numerical
behavior and the notebook runner.

## Catalog by financial workflow

| Notebook | What you will do | Run online |
| --- | --- | --- |
| [First swap valuation](valuation/swaps/tour.ipynb) | Set payment conventions and trade direction, then request PV, cashflows and quote risk | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/swaps/tour.ipynb) |
| [Discount curves](bootstrap/curves.ipynb) | Bootstrap SOFR, inspect nodes and pillars, and obtain discount factors, forwards and zero rates | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/bootstrap/curves.ipynb) |
| [Par swap quotes](valuation/swaps/par_swap.ipynb) | Use `Request.FairRate(0)` to quote fixed coupons across maturities | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/swaps/par_swap.ipynb) |
| [Currency conversion](valuation/swaps/currency_conversion.ipynb) | Read USD/CLP spot, value an ICP swap under USD collateral and display CLP payments | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/swaps/currency_conversion.ipynb) |
| [Fixed-rate bond](valuation/bonds/fixed_rate_bond.ipynb) | Enter a clean price and request yield, duration, Z-spread, payments and sensitivities | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/bonds/fixed_rate_bond.ipynb) |
| [Callable stepped-coupon bond](valuation/bonds/stepped_coupon_bond.ipynb) | Specify coupons, amortization and call windows, then value the bond at a quoted OAS using a Hull–White tree | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/bonds/stepped_coupon_bond.ipynb) |
| [Caps and caplets](valuation/caps/caps_and_caplets.ipynb) | Price a single caplet and a quarterly cap, then report rate and volatility risk in USD | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/caps/caps_and_caplets.ipynb) |
| [Loans](valuation/loans/loans.ipynb) | Set up amortization, interest resets, prepayment, funding and borrower credit terms | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/valuation/loans/loans.ipynb) |
| [Curves and volatility](volatilitysurface/curves_and_volatility.ipynb) | Plot Black volatility smiles and revalue a swap and caplet after separate market shocks | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/volatilitysurface/curves_and_volatility.ipynb) |
| [Short-rate simulations](hullwhite/simulations.ipynb) | Configure a Hull–White simulation, choose a seed and path count, and inspect the distribution of rates | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/hullwhite/simulations.ipynb) |
| [Building a portfolio](sensitivity/portfolio.ipynb) | Set trade sizes and sides, request portfolio reports and add a EUR position to a USD book | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/sensitivity/portfolio.ipynb) |
| [Payment aggregation](sensitivity/portfolio_aggregation.ipynb) | Inspect weighted coupons, distinguish fixing indices and export interest and principal reports | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/sensitivity/portfolio_aggregation.ipynb) |
| [Portfolio risk](sensitivity/portfolio_risk.ipynb) | Read risk contributions by trade and compute portfolio P&L under rate and volatility scenarios | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/sensitivity/portfolio_risk.ipynb) |
| [Scripted cashflows](scripting/scripted_cashflows.ipynb) | Define dated rate observations and payments for a caplet and an amortizing note | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/scripting/scripted_cashflows.ipynb) |
| [Exposure and XVA](cva/xva.ipynb) | Set up netting and collateral terms, then read exposure profiles, CVA, FVA and their risk measures | [Open in Colab](https://colab.research.google.com/github/jmelo11/quantsupport-python/blob/main/examples/cva/xva.ipynb) |

For commands by product, see the [valuation catalog](valuation/README.md).
The [portfolio and risk catalog](sensitivity/README.md) also includes a
standalone Python example that reports swap risk in different rate conventions.
For custom instruments and pricers, see the
[guide to extending valuation in Python](https://jmelo11.github.io/quantsupport-python/python/guide/risk.html#extending-valuation-in-python).

## Install and run

Use an activated virtual environment or Conda environment. To create a
virtual environment, run `python -m venv .venv` and activate it with
`source .venv/bin/activate` on macOS and Linux or
`.venv\Scripts\Activate.ps1` in PowerShell.

From the repository root, install the notebook dependencies and build the
native Python package from the same checkout.

```bash
python -m pip install maturin -r examples/requirements.txt
maturin develop -m Cargo.toml --release
python -m jupyterlab
```

Open a notebook under `examples/`, select the kernel for that environment
and run the cells in order. Jupyter starts each kernel in the notebook's
folder. If your editor uses a different working directory, select the folder
containing the notebook so imports such as `from market_data import load_market`
resolve to the local file.

### Running from the command line

The [runner](run_notebooks.py) starts each notebook in a fresh kernel in its
own folder. Use the same environment's Python from the repository root.
The first command runs all fifteen notebooks. The second runs the swaps
folder. The third saves two executed copies under `artifacts/notebooks`.

```bash
python examples/run_notebooks.py
python examples/run_notebooks.py valuation/swaps
python examples/run_notebooks.py hullwhite/simulations.ipynb sensitivity/portfolio_risk.ipynb --output-dir artifacts/notebooks
```

By default, the runner leaves the source files unchanged. Use `--write` to
save new outputs in the selected source notebooks. The default timeout is
600 seconds per cell. Use `--timeout` to change it.

The default kernel uses the interpreter that launched the runner. Use
`--kernel NAME` to select a registered kernel. The runner reports the
interpreter and package location, stops on cell errors and records Python
and package versions in the saved notebook's `execution_environment` metadata.
The documentation site displays those saved outputs.

## How the pieces fit

1. **Supply the market.** `QuoteStore` holds market quotes, `FixingStore`
   holds past observations and `FxStore` holds spot exchange rates.
   Configurations identify the quotes for each curve or surface.
   `MarketIndex.SOFR`, for example, connects a product to its SOFR inputs.
2. **Define the position.** The instrument holds the contract terms.
   `Trade` records the position and its direction. Use `Portfolio` to
   report multiple positions together.
3. **Request results.** Enter `with context:` and call
   `trade.evaluate(requests)` for one position or
   `context.evaluate(portfolio, requests)` for the whole book.
   Use `trade.evaluate()` for the position's value alone. The context builds
   curves, surfaces and simulations as needed inside the block.
   You can keep the returned numbers and pandas tables after it closes.
4. **Read the units.** `result.price` is the signed position PV in the
   reporting currency. Bond clean and dirty prices use quotation units,
   usually per 100 of principal. Cashflow tables show undiscounted payments
   in their original currencies. Receipts are positive and payments negative.

Rates and spreads use decimals. A rate of `0.04` means 4%. Multiply a rate
derivative by `0.0001` to estimate the signed P&L for a one-basis-point rise.
A Black volatility of `0.30` means 30%. Multiply its derivative by `0.01`
for a one-point rise. Use `Shock.exact` for one quote and `Shock` for a
family of quotes. A missing result may mean the measure was never requested.

For exposure calculations, `NettingSet` specifies which trades share a
client agreement. Reported profiles are averages at each date before
variation margin. CVA and FVA use exposures after margin.

## Helper files and market data

Keep the notebooks alongside their input files. The examples use illustrative
local markets and need no live data feed. Most folders provide a
`market_data.py` loader. The first two portfolio notebooks define their
markets inline.

| Inputs | Use |
| --- | --- |
| [USD market](data/hullwhite) | SOFR quotes, curve settings and Black caplet volatilities |
| [USD and CLP market](data/bootstrap) | Curves under USD collateral for the currency conversion example |
| [EUR loan market](data/loans) | Loan discounting, projection and credit inputs |
| [Bond tree](valuation/bonds/data/bond_tree.json) and [Fourier settings](valuation/bonds/data/bond_fourier.json) | The callable-bond notebook uses the tree configuration. The loader also supports backward Fourier evolution |
| [Simulation settings](hullwhite/data/simulation.json) | Hull–White calibration and path generation |
| [Script event builder](scripting/stepped_cashflows.py) | Scheduled payments on the amortizing note |
| [XVA settings](cva/data/xva.json) | Exposure model and simulation settings |

## Test suites

The [Python test suite](../tests) covers pricing conventions, numerical
relationships and risk calculations. For example, [market convention tests](../tests/test_market_conventions.py)
cover option parity and FX settlement, and [quote risk tests](../tests/test_quote_risk.py)
compare sensitivities with market revaluations. The [runner tests](test_run_notebooks.py)
cover kernel selection and notebook execution.

Run the suites separately from the repository root after installing the
package and notebook dependencies.

```bash
python -m unittest discover -s tests -v
python -m unittest discover -s examples -p test_run_notebooks.py -v
```
