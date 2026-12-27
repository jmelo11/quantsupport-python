"""Build dated script events for the tutorial's six-year semiannual note.

This helper handles only this note's schedule, so the notebooks can focus on
valuation. It writes the noncallable note: it does not model the issuer's call
and is not a general schedule builder.
"""

import quantsupport as qs


def underlying_script(bond):
    """Translate the tutorial contract's coupons and amortization to events.

    The note uses unadjusted semiannual dates, Actual/365 fixed accruals, and
    SOFR's Actual/360 floating accruals. Rates reset at accrual start. Issuer
    calls on the supplied bond are left out of the script.
    """
    terms = bond.to_dict()
    dates = _accrual_dates(terms)
    events = [
        _payment_event(terms, period, start, end, end == dates[-1])
        for period, (start, end) in enumerate(zip(dates, dates[1:]))
    ]
    return qs.ScriptedProduct.from_dict(
        {
            "name": "STEPPED-UNDERLYING",
            "currency": qs.Currency.USD,
            "result_variable": "bond",
            "events": events,
        }
    )


def _accrual_dates(terms):
    """Build the thirteen unadjusted boundaries of the twelve coupon periods."""
    start = qs.Date.parse(terms["start_date"])
    if (
        str(start + "6Y") != terms["maturity_date"]
        or terms["payment_frequency"] != "Semiannual"
        or terms["coupon_day_counter"] != "Actual365"
        or terms["currency"] != "USD"
    ):
        raise ValueError(
            "This translator only supports the tutorial's six-year semiannual USD note"
        )

    return [start + qs.Period(6 * period, qs.TimeUnit.Months) for period in range(13)]


def _coupon_terms(coupon, start, end):
    """Return the script rate expression and its contractual day counter."""
    if "FixedRateCoupon" in coupon:
        return str(coupon["FixedRateCoupon"]["rate"]["rate"]), "Actual365"

    floating = coupon.get("OptionEmbeddedCoupon", coupon.get("FloatingRateCoupon"))
    if floating is None:
        raise ValueError("Unsupported tutorial coupon definition")
    if floating["index"] != "SOFR" or floating["day_counter"] != "Actual360":
        raise ValueError("Floating coupons require SOFR and Actual/360")

    observation = f'RateIndex("SOFR", "{start}", "{end}")'
    payoff = (
        _payoff_expression(floating["payoff"], observation)
        if "OptionEmbeddedCoupon" in coupon
        else observation
    )
    return f"({payoff} + {floating['spread']})", floating["day_counter"]


def _payment_event(terms, period, start, end, final_payment):
    """Accrue on opening principal and repay its reduction at period end."""
    coupons = terms["coupons"]
    percentages = terms["notional_percentages"]
    # The last coupon and outstanding fraction repeat until maturity.
    coupon = coupons[min(period, len(coupons) - 1)]
    rate, day_counter = _coupon_terms(coupon, start, end)
    opening = percentages[min(period, len(percentages) - 1)]
    closing = 0.0 if final_payment else percentages[min(period + 1, len(percentages) - 1)]
    principal = terms["notional"] * (opening - closing)
    initialization = "bond = 0; " if period == 0 else ""
    return {
        "date": str(start),
        "code": (
            f'{initialization}accrual = cvg("{start}", "{end}", "{day_counter}"); '
            f"rate = {rate}; "
            f"bond pays {terms['notional'] * opening} * rate * accrual "
            f'+ {principal} on "{end}";'
        ),
    }


def _payoff_expression(payoff, observation):
    """Render native PayoffOps nodes in the library's script syntax."""
    if payoff == "Index":
        return observation
    if not isinstance(payoff, dict) or len(payoff) != 1:
        raise ValueError(f"Unsupported payoff expression: {payoff!r}")
    operation, operands = next(iter(payoff.items()))
    if operation == "Const":
        return repr(operands)
    if operation not in ("Min", "Max", "Plus", "Minus", "Times"):
        raise ValueError(f"Unsupported payoff operation: {operation}")
    left, right = (_payoff_expression(node, observation) for node in operands)
    if operation in ("Min", "Max"):
        return f"{operation.lower()}({left}, {right})"
    symbol = {"Plus": "+", "Minus": "-", "Times": "*"}[operation]
    return f"({left} {symbol} {right})"
