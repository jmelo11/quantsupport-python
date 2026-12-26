# Mortgage valuation

[Understanding mortgage cashflows and value](loans.ipynb) follows a EUR 250,000 mortgage
with 360 monthly payments over 30 years, from its first interest accrual to its
market value. It explains how the library
handles day count, French/bullet/balloon repayment, floating resets, introductory
fixed coupons over five years, coupon bounds, par lending rates, funding through EURIBOR plus a
spread curve, market scenarios, prepayment, and borrower recovery.
Tables and charts show how those assumptions affect payments, expected principal
life, income, and exposure to market quotes.

All valuations use `context.evaluate(trade, requests)`, as in the other product
examples. Loans use ordinary `qs.Trade` positions and dispatch directly to the
core Rust loan pricer. The walkthrough compares ESTR and EURIBOR12m discount
policies and uses typed `PricerConfiguration.loan(...)` settings for amortization
rebuilding and refinancing benchmarks. Those settings also apply to loan
portfolio members and scenarios.

The local [market_data.py](market_data.py) reads the illustrative 24 February 2026
EUR discount, EURIBOR12m, and borrower CDS inputs maintained in this repository.
Deposits anchor the short end; ESTR OIS and EURIBOR swaps extend the rate curves
through 35 years. EURIBOR swap quotes decline to 3.70% at five years, rise to
4.50% at twenty years, then decline to 4.15% at thirty-five years. Separate
coupon-rate and monthly-payment panels show how these inputs affect each reset.
Funding spreads and credit inputs cover the same horizon.
The notebook adds an explicit treasury funding spread curve and reprices fixed
and floating loans under benchmark and funding spread shocks.
The input files live in
[examples/data/loans](../../data/loans).

Follow the [shared setup](../../README.md#install-and-run), then execute the
walkthrough from the repository root:

```bash
python examples/run_notebooks.py valuation/loans
```

See the [valuation catalog](../README.md) for other products.

The notebook checks that total principal receipts equal the original loan
amount under each prepayment assumption. The final section reconstructs
the level monthly payment, discounts expected receipts, reprices both
par agreements and checks funding-spread PV01 by central differences.
Each monetary comparison allows one euro cent. Coupon bounds apply to
projected rates and exclude option time value. The borrower CDS quotes
serve as an illustrative credit proxy.
