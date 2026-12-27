"""Horizon contexts rebuild from generated inputs and preserve scenario scope."""

import math
import unittest

import quantsupport as qs
from market_fixtures import zero_rate_quotes


def source_context():
    identifiers = [f"ZeroRate_USD_SOFR_{tenor}" for tenor in ["0D", "1Y", "3Y", "10Y"]]
    quotes = qs.QuoteStore.from_dict(
        {
            "reference_date": "2026-01-05",
            "quotes": [
                dict(identifier=identifier, mid=value)
                for identifier, value in zip(identifiers, [0.025, 0.03, 0.04, 0.05])
            ],
        }
    )
    return qs.PricingContext(
        quotes,
        [
            qs.CurveConfiguration(
                "SOFR",
                identifiers,
                day_counter="Actual365",
                interpolator="Linear",
                enable_extrapolation=True,
            )
        ],
    )


class ForwardMarketTests(unittest.TestCase):
    def test_icp_projects_only_banking_days_and_accrues_across_year_end(self):
        quotes = qs.QuoteStore.from_dict(
            {
                "reference_date": "2026-12-30",
                "quotes": zero_rate_quotes("ICP", ["0D", "1Y"], [0.05, 0.05], "CLP"),
            }
        )
        curve = qs.CurveConfiguration(
            "ICP",
            quotes.identifiers(),
            "Actual365",
            "Linear",
            enable_extrapolation=True,
        )
        source = qs.PricingContext(
            quotes, [curve], csa_policy=qs.SingleCurveCSADiscountPolicy("CLP", "ICP")
        )
        future = source.advance_to(qs.ForwardMarketConfiguration("2027-01-05"))
        rates = future.fixings.to_dict()["values"]["ICP"]
        self.assertEqual(set(rates), {"2026-12-30", "2027-01-04"})
        # The zero curve uses ACT/365. The ICP fixing quotes simple ACT/360
        # interest through the next banking day, including the 31 December closure.
        for date, days in [("2026-12-30", 5), ("2027-01-04", 1)]:
            expected = math.expm1(0.05 * days / 365) * 360 / days
            self.assertAlmostEqual(rates[date], expected, places=12)

    def test_forward_variance_uses_the_supplied_day_count_across_a_leap_day(self):
        labels = [
            f"CapletFloorlet_USD_SOFR_3M_{expiry}_Absolute_0.040_Straddle_Black"
            for expiry in ("1Y", "2Y")
        ]
        quotes = qs.QuoteStore.from_dict(
            {
                "reference_date": "2026-01-05",
                "quotes": [
                    {"identifier": labels[0], "mid": 0.20},
                    {"identifier": labels[1], "mid": 0.30},
                ],
            }
        )
        surface = qs.VolatilitySurfaceConfiguration.from_dict(
            {"market_index": "SOFR", "quotes": labels, "extrapolation_policy": "Flat"}
        )
        source = qs.PricingContext(quotes, [], volatility_surfaces=[surface])
        # Flat extrapolation puts the three-year volatility at 30%. The
        # remaining two years include 29 February 2028 on an actual-day basis.
        for basis, remaining in [
            (qs.DayCounter.Thirty360, 2.0),
            ("Actual365", 731 / 365),
        ]:
            with self.subTest(basis=basis):
                configuration = qs.ForwardMarketConfiguration(
                    "2027-01-05",
                    volatility_roll="ForwardVariance",
                    volatility_day_counter=basis,
                )
                fields = configuration.to_dict()
                self.assertEqual(
                    fields["volatility_roll"], {"ForwardVariance": str(basis)}
                )
                future = source.advance_to(
                    qs.ForwardMarketConfiguration.from_dict(fields)
                )
                variance = (0.30**2 * (1 + remaining) - 0.20**2) / remaining
                self.assertAlmostEqual(
                    future.quotes.value(labels[1]) ** 2, variance, places=12
                )

    def test_only_forward_variance_requires_a_volatility_day_count(self):
        with self.assertRaisesRegex(
            qs.QuantSupportValueError, "volatility_day_counter"
        ):
            qs.ForwardMarketConfiguration(
                "2027-01-05", volatility_roll="ForwardVariance"
            )
        with self.assertRaisesRegex(qs.QuantSupportValueError, "ConstantTenor"):
            qs.ForwardMarketConfiguration(
                "2027-01-05", volatility_day_counter="Actual365"
            )

    def test_configuration_round_trip_and_horizon_curve(self):
        configuration = qs.ForwardMarketConfiguration("2026-07-06")
        restored = qs.ForwardMarketConfiguration.from_dict(configuration.to_dict())
        source = source_context()
        future = source.advance_to(restored)
        self.assertIsInstance(future, qs.PricingContext)
        self.assertEqual(str(future.reference_date), "2026-07-06")
        with source:
            expected = source.curve("SOFR").discount_factor(
                "2029-07-06"
            ) / source.curve("SOFR").discount_factor("2026-07-06")
        with future:
            self.assertAlmostEqual(
                future.curve("SOFR").discount_factor("2029-07-06"), expected
            )
        self.assertEqual(future.market_advancement_details["source_date"], "2026-01-05")
        self.assertEqual(str(source.reference_date), "2026-01-05")

    def test_active_source_scenarios_and_horizon_scenarios(self):
        configuration = qs.ForwardMarketConfiguration("2026-07-06")
        source = source_context()
        scenario = qs.Scenario([qs.Shock("SOFR", 0.01, qs.ScenarioType.Absolute)])
        baseline = source.advance_to(configuration)
        with source, scenario:
            advanced = source.advance_to(configuration)
        identifier = "ZeroRate_USD_SOFR_3Y"
        self.assertGreater(
            advanced.quotes.value(identifier), baseline.quotes.value(identifier)
        )
        with baseline:
            before = baseline.curve("SOFR").discount_factor("2029-07-06")
            with scenario:
                self.assertLess(
                    baseline.curve("SOFR").discount_factor("2029-07-06"), before
                )
        self.assertEqual(source.quotes.value(identifier), 0.04)

    def test_projected_fixings_and_backward_dates(self):
        source = source_context()
        future = source.advance_to(qs.ForwardMarketConfiguration("2026-01-13"))
        self.assertTrue(0.02 < future.fixings.fixing("SOFR", "2026-01-06") < 0.05)
        restored = qs.FixingStore.from_dict(future.fixings.to_dict())
        self.assertEqual(
            restored.fixing("SOFR", "2026-01-06"),
            future.fixings.fixing("SOFR", "2026-01-06"),
        )
        with self.assertRaises(qs.QuantSupportError):
            source.advance_to(qs.ForwardMarketConfiguration("2026-01-04"))
        with self.assertRaises(ValueError):
            qs.ForwardMarketConfiguration("2026-07-06", curve_roll="unknown")


if __name__ == "__main__":
    unittest.main()
