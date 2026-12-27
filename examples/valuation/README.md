# Valuation examples

Choose a product family. Each folder owns its notebooks, market loader and any
product-specific model settings.

| Product | Walkthroughs | Python command |
| --- | --- | --- |
| [Swaps](swaps/README.md) | First valuation, par coupon and currency conversion | `python examples/run_notebooks.py valuation/swaps` |
| [Bonds](bonds/README.md) | Fixed-rate bond analytics and callable stepped-coupon bonds | `python examples/run_notebooks.py valuation/bonds` |
| [Caps and caplets](caps/README.md) | Black option value and curve/volatility quote risk | `python examples/run_notebooks.py valuation/caps` |
| [Loans](loans/README.md) | Repayment schedules, resets, prepayment, fair rates, credit and risk | `python examples/run_notebooks.py valuation/loans` |

Follow the [shared setup](../README.md#install-and-run). From the repository
root, execute one product folder or all valuation examples:

```bash
python examples/run_notebooks.py valuation/loans
python examples/run_notebooks.py valuation
```

A folder selection includes its notebooks recursively. Every notebook starts
with a fresh kernel in its own folder, so loaders resolve their inputs locally.
Use `--output-dir artifacts/notebooks` to save executed copies outside the
canonical notebook folders. Add `--write` to persist real outputs in the source.

Use `Request.Value` for the position's present value and `Request.Cashflows()`
for scheduled payments in their original currencies. The swap examples
also show how to request a par coupon. The bond examples distinguish clean
prices per 100 of principal from the value of the full position.

Explore [portfolio sensitivity](../sensitivity/README.md) to work with multiple
trades or [scripted payoffs](../scripting/README.md) to define dated payments.
