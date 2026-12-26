"""Compare deposit, OIS and post-bootstrap zero-rate risk for one EUR swap.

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


def shifted_quotes(context, risk_basis, deposit, shift):
    """Rebuild the curve and reporting quotes after moving one deposit."""
    shock = qs.Shock.exact(deposit, shift, qs.ScenarioType.Absolute)
    with context, qs.Scenario(shocks=[shock]):
        view = risk_basis(context)
        return dict(zip(view.target_labels, view.target_values))


def check_deposit_risk(context, risk_basis, native, projected):
    """Apply the chain rule to recover each original deposit sensitivity."""
    shift = 1e-5
    for deposit in native.sensitivities.itertuples(index=False):
        upper = shifted_quotes(context, risk_basis, deposit.pillar, shift)
        lower = shifted_quotes(context, risk_basis, deposit.pillar, -shift)
        # Sum dPV/dQuote times dQuote/dDeposit over all reporting quotes.
        recovered = sum(
            quote.value * (upper[quote.pillar] - lower[quote.pillar]) / (2 * shift)
            for quote in projected.sensitivities.itertuples(index=False)
        )
        error_per_bp = (recovered - deposit.value) * 1e-4
        assert abs(error_per_bp) < 1e-5, (deposit.pillar, error_per_bp)


def main():
    reference = qs.Date(2026, 1, 15)
    context = deposit_market(reference)
    trade = receive_fixed_swap(reference)
    requests = [qs.Request.Value, qs.Request.Sensitivities]

    with context:
        native = context.evaluate(trade, requests)
        views = [
            ("Reprojected OIS quote risk", ois_risk, ois_risk(context)),
            ("Post-bootstrap zero-rate risk", zero_rate_risk, zero_rate_risk(context)),
        ]
    report("Original deposit quote risk", native)

    # Each view keeps its own copy of the market, so it works after the original
    # `with context:` block has ended.
    for label, risk_basis, view in views:
        with view:
            print(f"\n{label}: implied reporting quotes")
            for pillar, value in zip(view.target_labels, view.target_values):
                print(f"  {pillar}: {100 * value:.6f}%")
            result = view.evaluate(trade, requests)
            assert result.price == native.price
            assert set(result.sensitivities["pillar"]) == set(view.target_labels)
            report(label, result)
        check_deposit_risk(context, risk_basis, native, result)

    print("\nAll three risk bases give the same NPV and recover the deposit PV01s.")


def report(label, result):
    print(f"\n{label}: NPV = {result.price:.6f} EUR")
    table = result.sensitivities.copy()
    # All three bases here use annual decimal rates: +1 bp means +0.0001.
    table["+1 bp P&L (EUR)"] = table["value"] * 1e-4
    print(table.to_string(index=False, float_format=lambda value: f"{value:.6f}"))


if __name__ == "__main__":
    main()
