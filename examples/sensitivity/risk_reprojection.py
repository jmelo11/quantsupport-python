"""Report EUR swap sensitivities by deposit rate, par OIS rate and zero rate.

Run with a binding built from this checkout:
    python examples/sensitivity/risk_reprojection.py
"""

import quantsupport as qs


def deposit_market(reference):
    """Bootstrap the €STR curve from two simple deposit rates."""
    observations = [
        {"identifier": "FixedRateDeposit_EUR_ESTR_1Y", "mid": 0.03},
        {"identifier": "FixedRateDeposit_EUR_ESTR_2Y", "mid": 0.04},
    ]
    quotes = qs.QuoteStore.from_dict(
        {
            "reference_date": str(reference),
            "quotes": observations,
        }
    )
    curves = [
        qs.CurveConfiguration(
            "ESTR",
            [record["identifier"] for record in observations],
            day_counter="Actual365",
            interpolator="LogLinear",
            enable_extrapolation=True,
        )
    ]
    return qs.PricingContext(
        quotes,
        curves,
        csa_policy=qs.SingleCurveCSADiscountPolicy("EUR", "ESTR"),
    )


def receive_fixed_swap(reference):
    swap = qs.Swap(
        identifier="EUR-ESTR-18M",
        start_date=reference + "2D",
        maturity_date=reference + "18M",
        notional=1_000_000,
        fixed_rate=0.035,
        currency="EUR",
        market_index="ESTR",
    )
    return qs.Trade(swap, reference, qs.Side.LongReceive)


def ois_risk(context):
    """Derive par OIS rates from the curve fitted to deposits."""
    return context.reproject_risk(["OIS_EUR_ESTR_1Y", "OIS_EUR_ESTR_2Y"])


def zero_rate_risk(context):
    """Use continuously compounded zero rates at the curve's future nodes."""
    grid = qs.ZeroRateRisk(
        "ESTR",
        day_counter="Actual365",
        compounding="Continuous",
        frequency="Annual",
    )
    return context.with_zero_rate_risk([grid])


def main():
    reference = qs.Date(2026, 1, 15)
    context = deposit_market(reference)
    trade = receive_fixed_swap(reference)
    requests = [qs.Request.Value, qs.Request.Sensitivities]

    with context:
        deposit_result = context.evaluate(trade, requests)
        views = [
            ("Reprojected OIS quote risk", ois_risk(context)),
            ("Post-bootstrap zero-rate risk", zero_rate_risk(context)),
        ]
    print(f"Receive-fixed swap NPV is EUR {deposit_result.price:,.2f}.")
    report("Deposit quote risk", deposit_result)

    # Each view keeps its own copy of the market, so it works after the original
    # `with context:` block has ended.
    for label, view in views:
        with view:
            result = view.evaluate(trade, requests)
            implied_rates = dict(zip(view.target_labels, view.target_values))
        report(label, result, implied_rates)


def report(label, result, implied_rates=None):
    """Show signed first-order P&L for a one-basis-point rise in each rate."""
    table = result.sensitivities.rename(columns={"value": "dPV/dRate"})
    if implied_rates is not None:
        table["Implied rate (%)"] = table["pillar"].map(implied_rates) * 100
    table["+1 bp P&L (EUR)"] = table["dPV/dRate"] * 1e-4
    print(f"\n{label}")
    print(table.to_string(index=False, float_format=lambda value: f"{value:.6f}"))


if __name__ == "__main__":
    main()
