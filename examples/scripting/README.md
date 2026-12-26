# Scripted interest rate payments

[Script a caplet and an amortizing note](scripted_cashflows.ipynb)
shows how to create a `ScriptedProduct` from dated events and value it
with `PricingContext.evaluate_script`.

## Start with one event

The caplet observes SOFR in one year and pays three months later.
The event uses `RateIndex` for the rate observation, `cvg` for the
Actual/360 accrual fraction and `pays` for the dated payment.
The selected `result_variable` gives the USD present value. Other returned
variables represent quantities such as the average observed rate.

## Build a payment schedule

[stepped_cashflows.py](stepped_cashflows.py) translates the coupon and
principal terms of a six-year USD note into twelve semiannual events.
After the first fixed coupon, the floating coupons pay SOFR plus 60 bp,
floored at zero and capped at 6%. The script values the noncallable note.
The [callable bond example](../valuation/bonds/stepped_coupon_bond.ipynb)
covers issuer exercise.

Both products use the SOFR market loaded by [market_data.py](market_data.py)
and the [rate model configuration](../valuation/bonds/data/bond_tree.json).
The notebook shows how to set the path count and random seed for each
Monte Carlo valuation.

Follow the [shared setup](../README.md#install-and-run) and run the
notebook from the repository root.

```bash
python examples/run_notebooks.py scripting/scripted_cashflows.ipynb
```
