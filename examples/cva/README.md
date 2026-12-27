# Counterparty exposure and XVA

[Netting and variation margin](xva.ipynb) shows how to use
`PricingContext.run_xva` for two USD swaps. One receives fixed on
USD 1 million and the other pays fixed on USD 800,000. The notebook
groups them under one agreement, assigns them to separate agreements,
then disables variation margin for the shared agreement.

## Set up the market and agreements

- [xva.json](data/xva.json) specifies the SOFR linear Gaussian model,
  at-the-money caplet calibration, quarterly exposure grid and 1,024 paths.
- The [credit curve configuration](data/credit_curves.json) selects
  [CDS quotes](data/credit_quotes.json) for the counterparty.
- The notebook defines the funding spread curve and `CsaTerms` in Python.
  Both parties have a USD 1,000 threshold and a USD 500 minimum transfer.
  Calls settle on the simulation dates. The example assumes zero initial
  margin and no margin period of risk.

## Read the reports

Each entry in `exposures` identifies its netting set. Its `to_dataframe()`
method returns expected positive exposure, signed expected negative
exposure and average signed exposure by date. The plots show these
profiles before variation margin.

The `xva_values` table reports CVA and FVA using exposures after collateral.
CVA represents a positive loss amount. FVA uses signed exposure at each
period end and an Actual/365 accrual fraction.

Request `include_cs01=True` to see the estimated USD change in CVA for a
one-basis-point rise in each CDS par spread. The notebook also shows how
to read the raw funding derivatives in `sensitivities` and express them
in USD per basis point.

Follow the [shared setup](../README.md#install-and-run) and run the
notebook from the repository root.

```bash
python examples/run_notebooks.py cva/xva.ipynb
```
