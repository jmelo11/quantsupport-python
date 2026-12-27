Risk, netting, and extensibility
================================

Sensitivity labels define the experiment
----------------------------------------

A sensitivity measures how a value changes for a small move in one market
input. In a bootstrapped market, the input can be a deposit, swap, or
volatility quote. In a curve given directly as zero rates, it is the zero-rate
quote. A bond spread can also be an input of its own.

The pillar label names the input. The input's units tell you how to turn the
derivative into a change in money. Check those units, and the valuation
currency, before you add up a portfolio risk report.

For a small move in the inputs,

.. math::

   \Delta V \simeq \sum_k \frac{\partial V}{\partial q_k}\Delta q_k.

Scaling depends on the input:

- For a decimal rate, multiply the derivative by :math:`10^{-4}` to get the
  approximate change in money for +1 bp.
- For a lognormal volatility quoted as a decimal, one volatility point is
  usually a move of 0.01.
- A futures price moves in price points.

Do not apply one scaling to every row. Curve sensitivities also include the
derivatives of the curve calibration. Compare selected sensitivities with full
revaluation to check how good the linear approximation is.

The next check reuses ``context`` and ``trade`` from :doc:`first-valuation`.
It shifts both SOFR zero-rate quotes up and down, revalues the trade, and
compares the central difference with the sum of the two sensitivities.

.. code-block:: python
   :name: guide-python-scenario

   import math

   h = 0.00001
   up = qs.Scenario(shocks=[qs.Shock(
       target="SOFR", value=h, shock_type=qs.ScenarioType.Absolute,
   )])
   down = qs.Scenario(shocks=[qs.Shock(
       target="SOFR", value=-h, shock_type=qs.ScenarioType.Absolute,
   )])
   with context:
       base_result = trade.evaluate(["Value", "Sensitivities"])
       parallel_derivative = base_result.sensitivities["value"].sum()
       with up:
           up_value = trade.evaluate().price
       with down:
           down_value = trade.evaluate().price
       restored_value = trade.evaluate().price
   finite_difference = (up_value - down_value) / (2 * h)
   assert math.isclose(parallel_derivative, finite_difference, rel_tol=2e-5)
   assert math.isclose(restored_value, base_result.price, abs_tol=1e-8)
   print("Approximate +1bp change:", parallel_derivative * 0.0001)

How scenarios work:

- Enter the context first, then the ``Scenario``. The innermost active context
  provides the base market.
- Shocked curves and other objects are built separately, so the base market is
  not changed.
- Nested scenarios apply in the order you enter them.
- When a scenario exits, even because of an exception, the previous market
  comes back.
- You can reuse a scenario that is not active with another context.
- Do not keep curves or other market objects from a scenario after it ends.

An Absolute shock adds a value in the target's units. A Relative shock
multiplies by ``1 + value``.

Use ``qs.Shock.exact(identifier, 0.0001, qs.ScenarioType.Absolute)`` to
raise a single decimal rate quote by one basis point. The complete identifier
must match, ignoring ASCII case. Use ``shock.is_exact`` to check the mode and
``shock.matches(identifier)`` to check each candidate. A quote store rejects
duplicate identifiers even when their capitalization differs.

The usual ``qs.Shock(target, value, shock_type)`` constructor selects quote
families. If the target equals a quote identifier, that quote
matches. Otherwise the target is split at underscores, and a quote matches if
its identifier contains all of those parts (set membership, ignoring case,
order, and repeats). So a full identifier is **not an exact-only selector**.
Because repeated tenor or expiry parts are ignored, one full caplet identifier
can also select a caplet with another expiry. Overlapping shocks are all
applied in order, without deduplication, so one quote can move twice.

To move a whole family once, use one target for the family, for example
``CapletFloorlet_USD_SOFR`` instead of one shock per caplet. For a quoted
funding spread curve, ``OTHER:FUNDINGSPREAD`` selects its zero-rate quotes.
Adding a pillar narrows the match but still does not make it exact.

Inspect every transformed quote, including unexpected matches. Check that each
intended input moves exactly once before you treat a stress as a parallel
market move. A change in total NPV alone cannot show a quote that moved twice
or moved by mistake.

Changing the curve risk basis
-----------------------------

You can report curve risk against different inputs from the ones used to
build the curve:

- ``PricingContext.reproject_risk(instruments)`` reports risk against the
  implied quotes of another set of calibration instruments.
- ``with_zero_rate_risk(grids)`` reports risk against zero rates implied by the
  curve's discount factors.

Both methods return a ``RiskContext``. Inside each ``with view:`` block below,
``trade.evaluate(requests)`` reports sensitivities in the selected basis.
Pricing uses the original curves and interpolation, so values stay the same.

This example reuses ``context``, ``reference``, and ``trade`` from
:doc:`first-valuation`. Its zero-rate dates cover both original zero-rate
inputs, including the rate at the start of the curve.

.. code-block:: python
   :name: guide-python-risk-basis

   requests = [qs.Request.Value, qs.Request.Sensitivities]
   with context:
       original = trade.evaluate(requests)
       projected = context.reproject_risk([
           "OIS_USD_SOFR_1Y", "OIS_USD_SOFR_10Y",
       ])
       zero_context = context.with_zero_rate_risk([qs.ZeroRateRisk(
           "SOFR", dates=[reference + "1Y", reference + "10Y"],
           day_counter="Actual365", compounding="Continuous", frequency="Annual",
       )])

   for view in [projected, zero_context]:
       with view:
           result = trade.evaluate(requests)
           assert result.price == original.price
           assert set(result.sensitivities["pillar"]) == set(view.target_labels)
           print(list(zip(view.target_labels, view.target_values)))
           print(result.sensitivities)

A ``RiskContext`` keeps its own copy of its inputs and registered Python
pricers, so you can use it after the original context's ``with`` block ends.

- You cannot assign market inputs on a ``RiskContext``; that raises an error.
  Change the original context and create a new ``RiskContext``.
- A ``Scenario`` entered on a ``RiskContext`` shocks its source market and
  recalculates the new risk inputs. Both are restored when the scenario exits.
- A ``RiskContext`` created inside a scenario keeps that scenario's quotes.

The target instruments need no quotes in the quote store; their quotes are
solved from the original curves. Read ``source_labels``, ``target_labels``, and
``target_values`` to see the mapping.

Coverage rules:

- Target instruments must cover all discount and forward curve risk.
- Zero-rate grids must cover their selected curves and the curves those depend
  on.
- If the targets do not cover the risk, or the mapping is singular, an error
  is raised.
- If there are more targets than needed, risk is spread across them with the
  smallest Euclidean norm, in the target quote units.

``ZeroRateRisk`` defaults to Actual365, Continuous compounding, Annual
frequency, and the future nodes of the selected curve. Its optional ``dates``
accept ``Date``, ``datetime.date``, or ISO date strings. Multiply a decimal
zero-rate derivative by ``1e-4`` to estimate the P&L of +1 bp. Other risk
factors are reported as before. The mapping is linear and local. It does not
add model or simulation dependencies that the original pricer does not have.

This also works for a curve built from ``DiscountFactor`` quotes. The default
grid uses the curve's future nodes, so you need no extra zero-rate curve or
quotes:

.. code-block:: python

   with context:
       zeros = context.with_zero_rate_risk([qs.ZeroRateRisk(
           "ESTR", day_counter="Actual365", compounding="Continuous",
           frequency="Annual",
       )])
   with zeros:
       result = zeros.evaluate(portfolio, [qs.Request.Value, qs.Request.Sensitivities])
       report = result.sensitivities
       zero_rows = report["pillar"].str.startswith("ZeroRateRisk_")
       report.loc[zero_rows, "pv01"] = report.loc[zero_rows, "value"] * 1e-4

Use the index of the discount curve that the pricing policy selects. For a
composite curve, or a curve without nodes, pass future ``dates`` to
``ZeroRateRisk``. Custom dates must cover the curve's risk. If they do not, an
error is raised; no exposure is dropped.

A complete example is in ``examples/sensitivity/risk_reprojection.py``. Run it
from the repository root with a package built from this checkout:

.. code-block:: sh

   python examples/sensitivity/risk_reprojection.py

Portfolio aggregation
---------------------

Three notebooks show how to build a portfolio and read its reports.

- :doc:`How a portfolio works <../studies/notebooks/portfolio>` introduces
  position sizes, trade direction and supported requests. It adds a EUR
  deposit to a USD portfolio to show how the reporting currency works.
- :doc:`Portfolio aggregation <../studies/notebooks/portfolio-aggregation>`
  groups payments for six deposit and swap positions. It shows how to
  interpret weighted coupons and export the reports as CSV files.
- :doc:`Portfolio risk <../studies/notebooks/portfolio-risk>` shows the rate
  and volatility exposure of a swap, a bond and a caplet. It revalues the
  portfolio under separate market shocks to report scenario P&L.

A ``Portfolio`` is an ordered list of trades. The context values it with
``PortfolioPricer``, which supports Value, Sensitivities, and Cashflows and
values each trade with that trade's own pricer.

Built-in pricers convert values and sensitivities to the context's base
currency with its FX store, including FX sensitivities, before adding them up.
Cashflow reports keep the original currencies.

``result.cashflows`` keeps coupon types, accrual dates, contractual and
effective fixing indices, and signed notionals. Compatible coupons are merged
with weighted rates or spreads. In the notebook, the two deposits combine into
400,000 at 5.5%. SOFR and TermSOFR3m coupons, and coupons with opposite
directions, stay separate. ``result.cashflow_summary`` gives interest, capital,
other, and total amounts per payment date and currency. A fixed fee has type
``ConstantAmount`` and contributes to ``other``. Redemptions and disbursements
contribute to capital. Sensitivities are calculated trade by trade and then added.

To combine results, value each ``Trade`` under the same market assumptions,
then add up values and risk labels that are compatible. Two opposite positions
in the same contract cancel only after side and size are applied; their
unsigned cashflow amounts need not cancel. Adding cashflows in different
currencies does not give a portfolio PV in the reporting currency.

``EvaluationResults.sensitivities`` adds up rows with the same label and sorts
known tenors and pillar dates from shortest to longest, so 2Y comes before 10Y.
Labels without a known maturity come after the dated pillars.
``raw_sensitivities`` keeps the original rows in their original order.

For a portfolio risk report:

- Keep the trade identifier next to each trade's table before grouping by
  pillar.
- Keep the model and input units in the report.
- Compare the summed linear prediction with a full revaluation under the same
  scenario. Large shocks, options, calibration changes, and exercise boundaries
  make the linear prediction less reliable.

Exposure profiles and netting
-----------------------------

``NettingSet`` groups trades under one client's ``CsaTerms``. XVA supports
these products:

- ``Swap``
- ``CrossCurrencySwap``
- ``BasisSwap``
- ``FixFloatCrossCurrencySwap``
- ``FixedRateBond``
- ``FloatingRateNote``
- ``FixedRateDeposit``

Other products that the context can value, such as loans, callable bonds,
options, and trades with custom Python pricers, are not supported in XVA.

For the value :math:`V_p(t_i)` on path :math:`p` at date :math:`t_i`, the
stored profiles are averages at each date:

.. math::

   \operatorname{EPE}(t_i)&=\frac{1}{P}\sum_p\max(V_p(t_i),0),\\
   \operatorname{ENE}(t_i)&=\frac{1}{P}\sum_p\min(V_p(t_i),0),\\
   \operatorname{EE}(t_i)&=\operatorname{EPE}(t_i)+\operatorname{ENE}(t_i).

ENE is signed and never positive. The profiles are not PFE quantiles or
averages over time. Each value is in the engine's base currency at its future
simulation date, before variation margin. The profiles are not discounted and
are not adjustment PVs.

The example puts the swap from :doc:`first-valuation` in a netting set with
variation margin. XVA requires direct discount-factor inputs or the calibration
Jacobian that maps market quotes to discount factors. The example samples the
flat curve at two maturities, so rate risk is now per unit discount factor.
The eight paths keep the example small. Increase the path count and compare
different seeds before using these results in a risk report.

.. code-block:: python
   :name: guide-python-xva

   with context:
       curve = context.curve("SOFR")
       nodes = [
           {"identifier": f"DiscountFactor_USD_SOFR_{tenor}",
            "mid": curve.discount_factor(reference + tenor)}
           for tenor in ("1Y", "10Y")
       ]
   xva_quotes = qs.QuoteStore.from_dict({
       "reference_date": str(reference), "quotes": nodes,
   })
   xva_curve = qs.CurveConfiguration(
       "SOFR", xva_quotes.identifiers(), "Actual360", "LogLinear",
   )
   xva_configuration = qs.XvaConfig.from_dict({
       "model_configs": [{
           "market_index": "SOFR", "lambda": 0.05,
           "parameter_source": {"Fixed": {"sigma": 0.005}},
       }],
       "n_paths": 8, "seed": 42, "frequency": "Quarterly",
   })
   terms = qs.CsaTerms(
       collateral_index="SOFR", collateral_currency="USD",
       credit_spread=0.01, recovery=0.40, funding_spread=0.005,
       variation_margin=True, counterparty_threshold=1000,
       own_threshold=1000, minimum_transfer_amount=500,
   )
   agreement = qs.NettingSet("CLIENT-A", [trade], terms)
   with qs.PricingContext(xva_quotes, [xva_curve], csa_policy=policy) as xva_context:
       adjustments = xva_context.run_xva(xva_configuration, [agreement])
   print(adjustments.xva_values)
   profile = adjustments.exposures[0].to_dataframe()
   assert (profile["ee"] - profile["epe"] - profile["ene"]).abs().max() < 1e-8

``run_xva`` calculates CVA and FVA. It does not return DVA.

The domestic discount curve sets the time scale for rate simulation and
calibration. With a flat credit spread :math:`s_c` and recovery :math:`R`,
the engine uses a hazard rate of :math:`\lambda=s_c/(1-R)` on that same
basis. A calibrated credit curve uses its own day count to interpolate
survival probabilities.

FVA uses the signed exposure after variation margin at the end of each
interval. For one funding spread, the discounted adjustment is

.. math::

   \operatorname{FVA}
   \simeq \mathbb{E}\left[\sum_i
   D_{\mathrm{sys}}(0,t_i)\,s_f(t_i)\,
   \widetilde V_p(t_i)\,\Delta_i\right],

where :math:`\widetilde V` is the signed exposure and :math:`\Delta_i` is
the funding year fraction. A flat spread uses the domestic curve's day count.
An implied forward spread uses the funding curve's basis, while a spread
overlay accrues on its own basis. For a 90-day interval with a 20 bp forward
spread on ACT/365 and a 40 bp overlay on ACT/360, the combined accrual per
unit of exposure is ``0.002 * 90/365 + 0.004 * 90/360``.

The stored exposure profiles show values before variation margin. Both
CVA and FVA reflect the margin terms of the agreement.

XVA sensitivities and CDS spread risk
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

``adjustments.sensitivities`` contains derivatives per unit change in the
named parameter. With a credit curve, ``CVA.survival_per_unit`` identifies
a survival probability at one date. With a funding index,
``FVA.derived_forward_spread_per_unit`` identifies an implied forward spread.
Flat credit and funding spreads use decimal annual rates.

To measure CVA risk to CDS par spreads, set ``credit_index`` on the CSA and
supply the corresponding credit curve. Call
``context.run_xva(config, netting_sets, include_cs01=True)`` and read the
result's ``cs01`` table. Each row gives the signed change in CVA in reporting
currency for a one basis point increase in the named CDS quote. The projection
uses the credit bootstrap Jacobian, holding exposure, recovery, funding and
system discount factors fixed. The ``amount_per_bp`` column already includes
the factor of 0.0001. Flat credit spreads have no CDS quote mapping and
produce no rows. The default ``include_cs01=False`` leaves the table empty.

System/base discount factors used in the XVA calculation are numerical
snapshots held fixed, so they contribute no system-curve risk.
Calibrated sigma also omits curve/strike recalibration terms.
Check a proposed hedge with a full market revaluation to capture these dependencies.

Thresholds, minimum transfer amount, recovery, credit and funding indices, and
the model, path, and date grid are all economic or numerical assumptions.
Netting-set names must be unique within one run. The
:doc:`XVA notebook <../studies/notebooks/xva>` shows how to set up a client
agreement and read the exposure profiles and adjustment reports. The path
count and seed control the simulation size and reproducibility.

Extending valuation in Python
-----------------------------

You can add your own products and pricers in Python:

- ``Instrument`` holds the contract terms.
- ``Trade`` holds a position.
- ``Pricer`` implements the valuation.
- ``MarketDataProvider`` supplies the market data the pricer needs.
- ``Evaluator`` picks the pricer for a trade.

Ordinary Python classes and dataclasses with the right methods also work. Your
implementation is responsible for side, position size, requests, units, and
which cashflows it includes.

This example prices a fixed USD receipt with the market from the first
valuation.

.. code-block:: python
   :name: guide-python-extension

   class Receipt(qs.Instrument):
       def __init__(self, identifier, maturity, amount):
           super().__init__(identifier)
           self.maturity = maturity
           self.amount = amount

   class ReceiptTrade(qs.Trade):
       pass

   class ReceiptPricer(qs.Pricer):
       def evaluate(self, trade, requests, context):
           instrument = trade.instrument
           size = trade.notional if trade.notional is not None else 1.0
           value = (
               instrument.amount * size * trade.side.sign()
               * context.curve("SOFR").discount_factor(instrument.maturity)
           )
           return qs.EvaluationResults(
               context.evaluation_date, instrument.identifier,
               price=value if qs.Request.Value in requests else None,
           )

   receipt = Receipt("RECEIPT", reference + "1Y", 100)
   receipt_trade = ReceiptTrade(receipt, reference)
   context.register_pricer(ReceiptTrade, ReceiptPricer())
   with context:
       custom_result = receipt_trade.evaluate()
       print(custom_result.price)
   context.unregister_pricer(ReceiptTrade)

How registered pricers are chosen:

- The context looks for a pricer registered for the exact trade type, then for
  its base classes.
- Pricers registered in Python take precedence over built-in pricers.
- Register the trade type, not the instrument class.
- A trade subclass that is not registered and holds a built-in instrument is
  priced by the built-in pricer.

A standalone ``Evaluator`` can use your own market data provider. You do not
need to subclass every base interface.

This pricer returns only Value. Any other measure needs its own implementation
and testing. Sensitivities are not calculated automatically for Python code,
and XVA supports only the built-in products listed above.
