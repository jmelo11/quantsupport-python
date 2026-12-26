"""Contract, projection and settlement conventions checked against independent values."""

import math
import unittest

import quantsupport as qs
from market_fixtures import zero_rate_quotes


REFERENCE = qs.Date(2026, 2, 24)
NOTIONAL = 1_000_000.0
DOLLAR_RATE = 0.04
EURO_RATE = 0.02
SPOT = 1.10


def flat_curve(index, currency, rate):
    observations = zero_rate_quotes(index, ["0D", "2Y"], [rate] * 2, currency)
    labels = [record["identifier"] for record in observations]
    return qs.CurveConfiguration(index, labels, "Actual365", "Linear"), observations


def option_market():
    curve, observations = flat_curve(qs.MarketIndex.SOFR, "USD", DOLLAR_RATE)
    volatility_ids = [
        f"CapletFloorlet_USD_SOFR_3M_{expiry}_Absolute_{strike}_Straddle_Black"
        for expiry in ("3M", "1Y", "2Y")
        for strike in (0.03, 0.04, 0.05)
    ]
    observations.extend({"identifier": name, "mid": 0.25} for name in volatility_ids)
    surface = qs.VolatilitySurfaceConfiguration.from_dict(
        {"market_index": "SOFR", "quotes": volatility_ids}
    )
    return qs.PricingContext(
        qs.QuoteStore.from_dict({"reference_date": str(REFERENCE), "quotes": observations}),
        [curve],
        volatility_surfaces=[surface],
        csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
    )


class RateOptionTests(unittest.TestCase):
    start = REFERENCE + "1Y"
    end = REFERENCE + "15M"

    def optionlet(self, payoff, day_counter=None):
        return qs.MakeCapletFloorlet(
            identifier=payoff,
            start_accrual_date=self.start,
            end_accrual_date=self.end,
            strike=0.04,
            currency="USD",
            market_index="SOFR",
            payoff_type=payoff,
            day_counter=day_counter,
        ).build()

    def test_cap_floor_parity_uses_index_rate_and_contractual_accrual(self):
        # SOFR is quoted ACT/360, while the discount curve uses ACT/365.
        index_accrual = qs.DayCounter.Actual360.year_fraction(self.start, self.end)
        curve_time = qs.DayCounter.Actual365.year_fraction(self.start, self.end)
        forward = math.expm1(DOLLAR_RATE * curve_time) / index_accrual
        discount = math.exp(-DOLLAR_RATE * (1.0 + curve_time))
        with option_market() as context:
            for override, accrual in [(None, index_accrual), ("Actual365", curve_time)]:
                with self.subTest(day_counter=override):
                    prices = []
                    for payoff in ("Caplet", "Floorlet"):
                        option = self.optionlet(payoff, override)
                        restored = qs.CapletFloorlet.from_dict(option.to_dict())
                        self.assertEqual(restored.day_counter, option.day_counter)
                        trade = qs.Trade(restored, REFERENCE, notional=NOTIONAL)
                        prices.append(context.evaluate(trade).price)
                    self.assertAlmostEqual(
                        prices[0] - prices[1],
                        NOTIONAL * discount * accrual * (forward - 0.04),
                        places=7,
                    )
                    cap = qs.CapFloor(
                        "CAP", self.start, self.end, 0.04, NOTIONAL, "USD", "SOFR",
                        "Cap", day_counter=override,
                    )
                    rebuilt = qs.MakeCapFloor.from_dict(cap.to_dict()).build()
                    self.assertEqual(rebuilt.day_counter, option.day_counter)
                    self.assertAlmostEqual(
                        context.evaluate(qs.Trade(rebuilt, REFERENCE)).price, prices[0]
                    )

    def test_short_caplet_reverses_price_and_quote_risk(self):
        option = self.optionlet("Caplet", qs.DayCounter.Actual365)
        long = qs.Trade(option, REFERENCE, notional=NOTIONAL)
        short = qs.Trade(option, REFERENCE, qs.Side.PayShort, notional=NOTIONAL)
        requests = [qs.Request.Sensitivities, qs.Request.Value]
        with option_market() as context:
            bought = context.evaluate(long, requests)
            sold = context.evaluate(short, requests)
            self.assertGreater(bought.price, 0.0)
            self.assertAlmostEqual(sold.price, -bought.price)
            bought_risk = dict(bought.raw_sensitivities)
            sold_risk = dict(sold.raw_sensitivities)
            self.assertEqual(sold_risk.keys(), bought_risk.keys())
            for label, amount in bought_risk.items():
                self.assertAlmostEqual(sold_risk[label], -amount)
            pillar = "CapletFloorlet_USD_SOFR_3M_1Y_Absolute_0.04_Straddle_Black"
            bump = 1e-5
            values = []
            for shift in (bump, -bump):
                shock = qs.Shock.exact(pillar, shift, qs.ScenarioType.Absolute)
                with qs.Scenario([shock]):
                    values.append(context.evaluate(short).price)
            self.assertLess(sold_risk[pillar], 0.0)
            self.assertAlmostEqual(
                sold_risk[pillar], (values[0] - values[1]) / (2 * bump), places=4
            )


def fx_market():
    dollars, usd_quotes = flat_curve(qs.MarketIndex.SOFR, "USD", DOLLAR_RATE)
    euros, eur_quotes = flat_curve(qs.MarketIndex.collateral("EUR", "USD"), "EUR", EURO_RATE)
    fixings = qs.FixingStore()
    fixings.add(qs.MarketIndex.fx_pair("EUR", "USD"), REFERENCE - "1D", 1.14)
    fx = qs.FxStore()
    fx.add("EUR", "USD", SPOT)
    return qs.PricingContext(
        qs.QuoteStore.from_dict(
            {"reference_date": str(REFERENCE), "quotes": usd_quotes + eur_quotes}
        ),
        [dollars, euros],
        fixings=fixings,
        fx=fx,
        csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
    )


class FxSettlementTests(unittest.TestCase):
    def test_ndf_fixes_before_delivery_and_discounts_in_settlement_currency(self):
        future_date = REFERENCE + "6M"
        time_to_fixing = qs.DayCounter.Actual365.year_fraction(REFERENCE, future_date)
        forward = SPOT * math.exp((DOLLAR_RATE - EURO_RATE) * time_to_fixing)
        with fx_market() as context:
            for fixing_date, fixing in [(REFERENCE - "1D", 1.14), (future_date, forward)]:
                for currency, factor in [
                    ("USD", math.exp(-DOLLAR_RATE)),
                    ("EUR", math.exp(-EURO_RATE) * SPOT / fixing),
                ]:
                    with self.subTest(fixing_date=fixing_date, currency=currency):
                        ndf = qs.FxForward(
                            "NDF", REFERENCE + "1Y", "EUR", "USD",
                            forward_price=1.09,
                            fixing_date=fixing_date,
                            settlement_currency=currency,
                        )
                        trade = qs.Trade(ndf, REFERENCE - "1M", qs.Side.PayShort, notional=NOTIONAL)
                        result = context.evaluate(trade, ["Value", "FairRate"])
                        self.assertAlmostEqual(result.fair_rate, fixing)
                        self.assertAlmostEqual(
                            result.price, -NOTIONAL * (fixing - 1.09) * factor
                        )

    def test_partial_ndf_terms_and_unresolved_points_do_not_price_as_outrights(self):
        terms = ("NDF", REFERENCE + "1Y", "EUR", "USD")
        for partial in [{"fixing_date": REFERENCE}, {"settlement_currency": "USD"}]:
            with self.subTest(**partial), self.assertRaisesRegex(qs.QuantSupportError, "both"):
                qs.FxForward(*terms, forward_price=1.09, **partial)
        points = qs.FxForward(
            *terms, forward_points=0.01,
            fixing_date=REFERENCE + "6M", settlement_currency="USD",
        )
        with fx_market() as context, self.assertRaisesRegex(qs.QuantSupportError, "outright"):
            context.evaluate(qs.Trade(points, REFERENCE))
