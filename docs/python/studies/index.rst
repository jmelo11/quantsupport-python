Example notebooks
=================

These fifteen notebooks show how to use the Python API for pricing, risk
and simulation. A good starting point is the
:doc:`receive-fixed swap <notebooks/first-swap>`. It introduces the market
inputs, the contract and trade, and the requests that produce each report.
Use the :doc:`Python guide <../guide/index>` for shared conventions and the
:doc:`API reference <../../autoapi/quantsupport/index>` to look up a method.

Each page displays the code, tables and figures saved in the notebook.
To try different inputs, select **Open in Colab** on any page and choose
**Runtime → Run all** in a fresh Python runtime. The first code cell
installs QuantSupport from PyPI and downloads any companion files from
the matching GitHub release.

Curve construction
------------------

Build a SOFR curve from deposit and overnight indexed swap quotes. Inspect
the fitted discount factors, value a future payment and request forward
and continuous zero rates.

.. toctree::
   :maxdepth: 1

   notebooks/curves

Swaps and collateral currencies
-------------------------------

Value a receive-fixed swap and request par coupons across maturities.
For a CLP swap under USD collateral, use the FX store and collateral
policy to report PV in USD while keeping the payments in CLP.

.. toctree::
   :maxdepth: 1

   notebooks/first-swap
   notebooks/par-swap
   notebooks/currency-conversion

Fixed income and loans
----------------------

Enter a bond's clean price to obtain its yield, duration and Z-spread.
For a callable bond, set the coupon steps, principal schedule and call
windows and value it at a quoted option-adjusted spread. The loan example
covers amortization, interest resets, prepayment, funding and credit.

.. toctree::
   :maxdepth: 1

   notebooks/fixed-rate-bond
   notebooks/callable-bond
   notebooks/loans

Rate options and volatility
---------------------------

Read a forward rate and a Black volatility, then price a single caplet
and a quarterly cap. Plot volatility smiles and revalue a swap and a
caplet under separate interest-rate and volatility scenarios.

.. toctree::
   :maxdepth: 1

   notebooks/caps-and-caplets
   notebooks/curves-and-volatility

Short-rate simulation
---------------------

Configure a Hull–White simulation, choose a path count and random seed,
and inspect the distribution of short rates at future dates.

.. toctree::
   :maxdepth: 1

   notebooks/simulations

Portfolio risk
--------------

Build positions and request portfolio results. Read weighted coupons,
distinguish fixing indices and report principal and interest by payment
date. The final notebook shows how to report each trade's risk contribution
and estimate portfolio P&L under rate and volatility scenarios.

.. toctree::
   :maxdepth: 1

   notebooks/portfolio
   notebooks/portfolio-aggregation
   notebooks/portfolio-risk

Scripted payoffs
----------------

Use dated events to observe rates and schedule payments for a caplet and
an amortizing note. Read the script variables returned by the pricing
context.

.. toctree::
   :maxdepth: 1

   notebooks/scripted-cashflows

Exposure and XVA
----------------

Group trades under a client agreement and set credit, funding and margin
terms. Read exposure profiles, credit and funding valuation adjustments
and their sensitivities.

.. toctree::
   :maxdepth: 1

   notebooks/xva

Running the notebooks
---------------------

Follow the
`installation instructions <https://github.com/jmelo11/quantsupport-python/blob/main/examples/README.md#install-and-run>`_
to build the package and install the notebook dependencies in the same
environment. Run either command from the repository root.

.. code-block:: console

   python examples/run_notebooks.py
   python examples/run_notebooks.py valuation/swaps --write

The first command runs all notebooks in fresh kernels and leaves source
files unchanged. The second saves new outputs for the swap notebooks.
The runner uses the current Python interpreter unless you select a kernel.
Saved notebooks record Python and package versions in their
``execution_environment`` metadata. Each page links to the source notebook
and its companion files.

For pricing identities, market conventions and sensitivity calculations,
see the `Python test suite <https://github.com/jmelo11/quantsupport-python/tree/main/tests>`_.
The `runner tests <https://github.com/jmelo11/quantsupport-python/blob/main/examples/test_run_notebooks.py>`_
cover kernel selection and notebook execution.
