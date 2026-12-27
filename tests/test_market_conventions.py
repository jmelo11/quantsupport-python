"""Index, holiday, option accrual and FX settlement conventions."""

import ast
import json
import math
import tempfile
import unittest
from pathlib import Path

import quantsupport as qs
from market_fixtures import zero_rate_quotes
from quantsupport import time

REFERENCE = qs.Date(2026, 2, 24)
NOTIONAL = 1_000_000.0
DOLLAR_RATE = 0.04
EURO_RATE = 0.02
SPOT = 1.10

NEW_INDICES = (
    "FedFunds",
    "CDI",
    "IBR",
    "DESTR",
    "KOFR",
    "ZARONIA",
    "BBSW1m",
    "BBSW2m",
    "BBSW3m",
    "BBSW4m",
    "BBSW6m",
    "BKBM1m",
    "BKBM2m",
    "BKBM3m",
    "BKBM4m",
    "BKBM6m",
    "NIBOR1m",
    "NIBOR3m",
    "NIBOR6m",
    "NIBOR12m",
    "SHIBOR1d",
    "SHIBOR1w",
    "SHIBOR2w",
    "SHIBOR1m",
    "SHIBOR3m",
    "SHIBOR6m",
    "SHIBOR12m",
    "EURIBOR1w",
)
MARKETS = {
    "Australia": ("Settlement", "ASX"),
    "Canada": ("Settlement", "TSX"),
    "NewZealand": ("Wellington", "Auckland"),
    "SouthKorea": ("Settlement", "KRX"),
    "China": ("SSE", "IB"),
}


class MarketConventionTests(unittest.TestCase):
    def test_public_calendars_market_enums_and_stub_declarations(self):
        for country, variants in MARKETS.items():
            enum_name = f"{country}Market"
            enum = getattr(qs, enum_name)
            self.assertIs(enum, getattr(time, enum_name))
            self.assertIn(enum_name, qs.__all__)
            self.assertIn(enum_name, time.__all__)
            for variant in variants:
                calendar = getattr(qs.Calendar, country)(market=getattr(enum, variant))
                canonical = f"{country}({variant})"
                self.assertEqual(calendar.name(), canonical)
                self.assertEqual(qs.Calendar(canonical).name(), canonical)
                self.assertEqual(str(enum.parse(variant.lower())), variant)
        for country in ("Switzerland", "Norway", "Sweden", "Denmark", "SouthAfrica"):
            self.assertEqual(getattr(qs.Calendar, country).name(), country)
        stubs = Path(__file__).resolve().parents[1] / "python/quantsupport"
        declarations = ast.parse((stubs / "time/__init__.pyi").read_text())
        classes = {
            node.name for node in declarations.body if isinstance(node, ast.ClassDef)
        }
        self.assertTrue({f"{country}Market" for country in MARKETS} <= classes)
        declarations = ast.parse((stubs / "market/__init__.pyi").read_text())
        index = next(
            node
            for node in declarations.body
            if isinstance(node, ast.ClassDef) and node.name == "MarketIndex"
        )
        constants = {
            node.target.id for node in index.body if isinstance(node, ast.AnnAssign)
        }
        self.assertTrue(set(NEW_INDICES) <= constants)
        for name in NEW_INDICES:
            self.assertEqual(
                qs.MarketIndex.parse(name.lower()), getattr(qs.MarketIndex, name)
            )

    def test_holidays_working_weekends_and_schedule_adjustment(self):
        self.assertFalse(qs.Calendar.Canada().is_business_day("2026-09-30"))
        self.assertTrue(
            qs.Calendar.Canada(market=qs.CanadaMarket.TSX).is_business_day("2026-09-30")
        )
        self.assertFalse(qs.Calendar.China().is_business_day("2026-02-14"))
        calendar = qs.Calendar.China(market=qs.ChinaMarket.IB)
        self.assertTrue(calendar.is_business_day("2026-02-14"))
        self.assertFalse(
            calendar.with_added_holiday("2026-02-14").is_business_day("2026-02-14")
        )
        self.assertTrue(calendar.is_business_day("2026-02-14"))
        self.assertEqual(qs.Calendar.Sweden.adjust("2026-06-19"), qs.Date(2026, 6, 22))

    def test_colombian_overnight_index_and_observed_holidays(self):
        calendar = qs.Calendar.Colombia
        self.assertTrue(calendar.is_business_day("2026-03-19"))
        self.assertTrue(calendar.is_holiday("2026-03-23"))  # St Joseph's Day observed.
        self.assertTrue(calendar.is_holiday("2026-08-07"))  # Battle of Boyacá.
        quotes = qs.QuoteStore.from_dict(
            {
                "reference_date": "2026-02-24",
                "quotes": [
                    {"identifier": "FixedRateDeposit_COP_IBR_1D", "mid": 0.08},
                    {"identifier": "OIS_COP_IBR_2Y", "mid": 0.085},
                ],
            }
        )
        curve = qs.CurveConfiguration(qs.MarketIndex.IBR, quotes.identifiers())
        with qs.PricingContext(
            quotes, [curve], csa_policy=qs.SingleCurveCSADiscountPolicy("COP", "IBR")
        ) as context:
            factor = context.curve("IBR").discount_factor("2028-02-24")
            self.assertTrue(0 < factor < 1)

    def test_snapshot_select_restores_every_added_index(self):
        store = qs.MarketSnapshotStore()
        for day, rate in ((15, 0.03), (16, 0.06)):
            context = qs.PricingContext(
                quotes=qs.QuoteStore.from_dict(
                    {
                        "reference_date": f"2026-01-{day}",
                        "quotes": [
                            {"identifier": f"ZeroRate_USD_{name}_{tenor}", "mid": rate}
                            for name in NEW_INDICES
                            for tenor in ["0D", "2Y"]
                        ],
                    }
                ),
                curves=[
                    qs.CurveConfiguration(
                        market_index=getattr(qs.MarketIndex, name),
                        quotes=[
                            f"ZeroRate_USD_{name}_{tenor}" for tenor in ["0D", "2Y"]
                        ],
                    )
                    for name in NEW_INDICES
                ],
            )
            store.insert(
                qs.MarketSnapshot.from_context(qs.DateTime(2026, 1, day, 10), context)
            )
        with tempfile.TemporaryDirectory() as directory:
            path = str(Path(directory) / "markets.json")
            store.to_json(path)
            restored = qs.MarketSnapshotStore.from_dict(
                json.loads(Path(path).read_text(encoding="utf-8"))
            )
        discounts = []
        for day in (15, 16):
            selector = qs.SnapshotSelector(
                qs.DateTime(2026, 1, day, 10), rule=qs.SnapshotSelectionRule.Exact
            )
            selected = restored.select(selector)
            self.assertEqual(selected.timestamp, selector.timestamp)
            self.assertEqual(
                {config["market_index"] for config in selected.to_dict()["curves"]},
                set(NEW_INDICES),
            )
            with restored.pricing_context(selector) as historical:
                values = [
                    historical.curve(getattr(qs.MarketIndex, name)).discount_factor(
                        "2027-01-15"
                    )
                    for name in NEW_INDICES
                ]
                self.assertTrue(all(0 < value < 1 for value in values))
                self.assertEqual(historical.evaluation_date, qs.Date(2026, 1, day))
                discounts.append(values)
        self.assertTrue(all(later < earlier for earlier, later in zip(*discounts)))

    def test_snapshot_preserves_calendar_conventions_and_bootstraps(self):
        fields = [""] * 23
        fields[5] = "JointCalendar(JoinHolidays,Canada(Settlement),Switzerland)"
        fields[8] = "Canada(Settlement)"
        identifier = "OIS_CAD_CORRA_1Y_" + "_".join(fields)
        context = qs.PricingContext(
            quotes=qs.QuoteStore.from_dict(
                {
                    "reference_date": "2026-01-15",
                    "quotes": [{"identifier": identifier, "mid": 0.03}],
                }
            ),
            curves=[
                qs.CurveConfiguration(
                    market_index=qs.MarketIndex.CORRA, quotes=[identifier]
                )
            ],
            csa_policy=qs.SingleCurveCSADiscountPolicy(
                collateral_currency=qs.Currency.CAD,
                collateral_index=qs.MarketIndex.CORRA,
            ),
        )
        snapshot = qs.MarketSnapshot.from_context(qs.DateTime(2026, 1, 15, 10), context)
        archive = qs.MarketSnapshotStore.from_dict([snapshot.to_dict()])
        selector = qs.SnapshotSelector(snapshot.timestamp)
        self.assertEqual(
            archive.select(selector).to_dict()["curves"][0]["quotes"], [identifier]
        )
        with archive.pricing_context(selector) as historical:
            self.assertTrue(
                0
                < historical.curve(qs.MarketIndex.CORRA).discount_factor("2027-01-15")
                < 1
            )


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
        qs.QuoteStore.from_dict(
            {"reference_date": str(REFERENCE), "quotes": observations}
        ),
        [curve],
        volatility_surfaces=[surface],
        csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
    )


class BasisSwapTests(unittest.TestCase):
    def test_basis_swap_side_reverses_value_and_both_curve_exposures(self):
        overnight, overnight_quotes = flat_curve(qs.MarketIndex.SOFR, "USD", 0.04)
        term, term_quotes = flat_curve(qs.MarketIndex.TermSOFR3m, "USD", 0.045)
        quotes = qs.QuoteStore.from_dict(
            {"reference_date": str(REFERENCE), "quotes": overnight_quotes + term_quotes}
        )
        swap = qs.BasisSwap(
            "BASIS",
            REFERENCE + "1Y",
            REFERENCE + "2Y",
            NOTIONAL,
            "USD",
            "SOFR",
            "TermSOFR3m",
            pay_spread=0.001,
        )
        with qs.PricingContext(
            quotes,
            [overnight, term],
            csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
        ) as context:
            long, short = [
                context.evaluate(
                    qs.Trade(swap, REFERENCE, side), ["Value", "Sensitivities"]
                )
                for side in (qs.Side.LongReceive, qs.Side.ShortPay)
            ]
        self.assertGreater(long.price, 0)
        self.assertAlmostEqual(short.price, -long.price, delta=1e-7)
        risks = dict(short.raw_sensitivities)
        self.assertTrue(any(risks.values()))
        for label, amount in long.raw_sensitivities:
            self.assertAlmostEqual(risks[label], -amount, delta=1e-7)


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

    def cap(self, day_counter=None):
        return qs.CapFloor(
            "CAP",
            self.start,
            self.end,
            0.04,
            NOTIONAL,
            "USD",
            "SOFR",
            "Cap",
            day_counter=day_counter,
        )

    @staticmethod
    def hull_white(family, parameter_source, index="SOFR"):
        model = {"HullWhite": {"alpha": 0.1, "parameter_source": parameter_source}}
        return qs.PricerConfiguration.from_dict(
            {
                "instrument_type": family,
                "pricer": "HullWhiteClosedForm",
                "models": [{"market_index": index, "model": model}],
            }
        )

    def assert_offsetting_positions(self, bought, sold):
        self.assertGreater(bought.price, 0.0)
        self.assertAlmostEqual(bought.price, -sold.price)
        bought_risk = dict(bought.raw_sensitivities)
        sold_risk = dict(sold.raw_sensitivities)
        self.assertEqual(bought_risk.keys(), sold_risk.keys())
        for label, amount in bought_risk.items():
            self.assertAlmostEqual(amount, -sold_risk[label])

    def test_cap_and_caplet_choose_pricers_independently_for_the_same_index(self):
        cap = qs.Trade(self.cap(), REFERENCE)
        caplet = qs.Trade(self.optionlet("Caplet"), REFERENCE, notional=NOTIONAL)
        context = option_market()
        with context:
            default_price = context.evaluate(caplet).price
            self.assertGreater(default_price, 0.0)
        context.pricer_configurations = [
            self.hull_white("CapFloor", {"Fixed": {"sigma": 0.0}}),
            qs.PricerConfiguration.from_dict(
                {
                    "instrument_type": "CapletFloorlet",
                    "pricer": "BlackClosedForm",
                }
            ),
        ]
        with context:
            # At zero volatility the out-of-the-money cap has no time value.
            self.assertEqual(context.evaluate(cap).price, 0.0)
            self.assertAlmostEqual(context.evaluate(caplet).price, default_price)

    def test_fixed_hull_white_cap_and_short_caplet_offset_without_a_surface(self):
        context = option_market()
        context.volatility_surface_configurations = []
        context.pricer_configurations = [
            self.hull_white(family, {"Fixed": {"sigma": 0.01}})
            for family in ("CapFloor", "CapletFloorlet")
        ]
        cap = qs.Trade(self.cap(), REFERENCE)
        caplet = qs.Trade(
            self.optionlet("Caplet"), REFERENCE, qs.Side.ShortPay, notional=NOTIONAL
        )
        with context:
            bought = context.evaluate(cap, ["Value", "Sensitivities"])
            sold = context.evaluate(caplet, ["Value", "Sensitivities"])
            self.assert_offsetting_positions(bought, sold)
            curve_risk = dict(bought.raw_sensitivities)
            self.assertGreater(curve_risk["ZeroRate_USD_SOFR_2Y"], 0.0)

    def test_unsupported_cap_configurations_do_not_fall_back_to_black(self):
        calibrated = {
            "Calibrated": {
                "source": {"Surface": {"market_index": "SOFR"}},
                "calibration_basket": {"strike": "Atm"},
            }
        }
        monte_carlo = qs.PricerConfiguration.from_dict(
            {
                "instrument_type": "CapFloor",
                "pricer": "BlackMonteCarlo",
            }
        )
        other_index = self.hull_white("CapFloor", {"Fixed": {"sigma": 0.01}}, "ESTR")
        for configuration, message in (
            (other_index, "fixed sigma for SOFR"),
            (self.hull_white("CapFloor", calibrated), "fixed sigma for SOFR"),
            (monte_carlo, "got BlackMonteCarlo"),
        ):
            with self.subTest(configuration=configuration):
                context = option_market()
                context.pricer_configurations = [configuration]
                with (
                    context,
                    self.assertRaisesRegex(qs.QuantSupportValueError, message),
                ):
                    context.evaluate(qs.Trade(self.cap(), REFERENCE))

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
                    cap = self.cap(override)
                    rebuilt = qs.MakeCapFloor.from_dict(cap.to_dict()).build()
                    self.assertEqual(rebuilt.day_counter, option.day_counter)
                    self.assertAlmostEqual(
                        context.evaluate(qs.Trade(rebuilt, REFERENCE)).price, prices[0]
                    )

    def test_short_caplet_reverses_price_and_quote_risk(self):
        option = self.optionlet("Caplet", qs.DayCounter.Actual365)
        long = qs.Trade(option, REFERENCE, notional=NOTIONAL)
        short = qs.Trade(option, REFERENCE, qs.Side.ShortPay, notional=NOTIONAL)
        requests = [qs.Request.Sensitivities, qs.Request.Value]
        with option_market() as context:
            bought = context.evaluate(long, requests)
            sold = context.evaluate(short, requests)
            self.assert_offsetting_positions(bought, sold)
            sold_risk = dict(sold.raw_sensitivities)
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


def fx_market(volatility=None):
    dollars, usd_quotes = flat_curve(qs.MarketIndex.SOFR, "USD", DOLLAR_RATE)
    euros, eur_quotes = flat_curve(
        qs.MarketIndex.collateral("EUR", "USD"), "EUR", EURO_RATE
    )
    fixings = qs.FixingStore()
    fixings.add(qs.MarketIndex.fx_pair("EUR", "USD"), REFERENCE - "1D", 1.14)
    fx = qs.FxStore()
    fx.add("EUR", "USD", SPOT)
    surfaces = []
    quotes = usd_quotes + eur_quotes
    if volatility is not None:
        labels = [
            f"FxCall_EURUSD_{expiry}_Absolute_{strike}"
            for expiry in ("6M", "1Y", "2Y")
            for strike in (0.65, 1.10, 1.65)
        ]
        quotes.extend({"identifier": name, "mid": volatility} for name in labels)
        surfaces.append(
            qs.VolatilitySurfaceConfiguration.from_dict(
                {
                    "market_index": {"FxPair": {"base": "EUR", "quote": "USD"}},
                    "quotes": labels,
                    "smile_type": "Strike",
                    "volatility_type": "Black",
                }
            )
        )
    return qs.PricingContext(
        qs.QuoteStore.from_dict({"reference_date": str(REFERENCE), "quotes": quotes}),
        [dollars, euros],
        fixings=fixings,
        fx=fx,
        volatility_surfaces=surfaces,
        csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
    )


class FxSettlementTests(unittest.TestCase):
    def test_fx_option_pair_preserves_call_put_parity_in_quote_currency(self):
        def premium(kind):
            option = qs.FxOption("EURUSD", REFERENCE + "1Y", SPOT, kind, "EUR", "USD")
            return context.evaluate(
                qs.Trade(option, REFERENCE, notional=NOTIONAL)
            ).price

        with fx_market(volatility=0.20) as context:
            call, put = premium("Call"), premium("Put")
        self.assertGreater(put, 0)
        expected = NOTIONAL * SPOT * (math.exp(-EURO_RATE) - math.exp(-DOLLAR_RATE))
        self.assertAlmostEqual(call - put, expected, delta=1e-7)

    def test_ndf_fixes_before_delivery_and_discounts_in_settlement_currency(self):
        future_date = REFERENCE + "6M"
        time_to_fixing = qs.DayCounter.Actual365.year_fraction(REFERENCE, future_date)
        forward = SPOT * math.exp((DOLLAR_RATE - EURO_RATE) * time_to_fixing)
        observations = [(REFERENCE - "1D", 1.14), (future_date, forward)]
        with fx_market() as context:
            for fixing_date, fixing in observations:
                for currency, factor in [
                    ("USD", math.exp(-DOLLAR_RATE)),
                    ("EUR", math.exp(-EURO_RATE) * SPOT / fixing),
                ]:
                    with self.subTest(fixing_date=fixing_date, currency=currency):
                        ndf = qs.FxForward(
                            "NDF",
                            REFERENCE + "1Y",
                            "EUR",
                            "USD",
                            forward_price=1.09,
                            fixing_date=fixing_date,
                            settlement_currency=currency,
                        )
                        trade = qs.Trade(
                            ndf, REFERENCE - "1M", qs.Side.ShortPay, notional=NOTIONAL
                        )
                        result = context.evaluate(trade, ["Value", "FairRate"])
                        self.assertAlmostEqual(result.fair_rate, fixing)
                        self.assertAlmostEqual(
                            result.price, -NOTIONAL * (fixing - 1.09) * factor
                        )

    def test_partial_ndf_terms_and_unresolved_points_do_not_price_as_outrights(self):
        terms = ("NDF", REFERENCE + "1Y", "EUR", "USD")
        for partial in [{"fixing_date": REFERENCE}, {"settlement_currency": "USD"}]:
            with (
                self.subTest(**partial),
                self.assertRaisesRegex(qs.QuantSupportError, "both"),
            ):
                qs.FxForward(*terms, forward_price=1.09, **partial)
        points = qs.FxForward(
            *terms,
            forward_points=0.01,
            fixing_date=REFERENCE + "6M",
            settlement_currency="USD",
        )
        with (
            fx_market() as context,
            self.assertRaisesRegex(qs.QuantSupportError, "outright"),
        ):
            context.evaluate(qs.Trade(points, REFERENCE))


if __name__ == "__main__":
    unittest.main()
