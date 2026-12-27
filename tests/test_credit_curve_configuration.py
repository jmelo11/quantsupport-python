"""Native credit configuration loading, bootstrapping, and Python pricing."""

import json
import math
import tempfile
import unittest
from pathlib import Path

import quantsupport as qs


class CreditCurveConfigurationTests(unittest.TestCase):
    reference_date = "2026-02-24"
    cds_quotes = tuple(f"Cds_CLIENT-A_USD_{tenor}" for tenor in ("1Y", "3Y", "5Y"))

    def specification(self):
        return {
            "market_index": {"Credit": "CLIENT-A"},
            "currency": "USD",
            "discount_index": "SOFR",
            "recovery": 0.4,
            "quotes": list(self.cds_quotes),
        }

    def market(self, caplet_volatilities=None):
        rate_quotes = ["FixedRateDeposit_USD_SOFR_1D", "OIS_USD_SOFR_5Y"]
        mid_quotes = dict(
            zip([*rate_quotes, *self.cds_quotes], [0.04, 0.04, 0.01, 0.012, 0.015])
        )
        mid_quotes.update(caplet_volatilities or {})
        quotes = qs.QuoteStore.from_dict(
            {
                "reference_date": self.reference_date,
                "quotes": [
                    {
                        "identifier": identifier,
                        "mid": mid,
                        "bid": mid,
                        "ask": mid,
                    }
                    for identifier, mid in mid_quotes.items()
                ],
            }
        )
        curves = [
            qs.CurveConfiguration.from_dict(
                {
                    "market_index": "SOFR",
                    "quotes": rate_quotes,
                }
            )
        ]
        return quotes, curves

    def make_context(self, specification=None, *, caplet_volatilities=None):
        quotes, curves = self.market(caplet_volatilities)
        configuration = qs.CreditCurveConfiguration.from_dict(
            self.specification() if specification is None else specification
        )
        surfaces = []
        if caplet_volatilities:
            surfaces.append(
                qs.VolatilitySurfaceConfiguration.from_dict(
                    {"market_index": "SOFR", "quotes": list(caplet_volatilities)}
                )
            )
        return qs.PricingContext(
            quotes,
            curves,
            csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
            credit_curves=[configuration],
            volatility_surfaces=surfaces,
        )

    def test_native_defaults_and_explicit_fields_round_trip(self):
        expected = dict(
            self.specification(),
            day_counter="Actual360",
            premium_frequency="Quarterly",
            interpolator="LogLinear",
            enable_extrapolation=True,
        )
        configuration = qs.CreditCurveConfiguration.from_dict(self.specification())
        self.assertEqual(configuration.to_dict(), expected)
        self.assertIn("CreditCurveConfiguration", repr(configuration))
        explicit = dict(
            expected,
            day_counter="Actual365",
            premium_frequency="Semiannual",
            enable_extrapolation=False,
        )
        self.assertEqual(
            qs.CreditCurveConfiguration.from_dict(explicit).to_dict(), explicit
        )

    def test_list_loaders_accept_native_and_compatible_shapes(self):
        specification = self.specification()
        expected = qs.CreditCurveConfiguration.from_dict(specification).to_dict()
        shapes = [
            specification,
            [specification],
            {"credit_curve_specs": [specification]},
        ]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "credit_curves.json"
            for shape in shapes:
                with self.subTest(shape=shape):
                    path.write_text(json.dumps(shape), encoding="utf-8")
                    for configurations in [
                        qs.CreditCurveConfiguration.from_dict_list(shape),
                        qs.CreditCurveConfiguration.from_dict_list(
                            json.loads(Path(path).read_text(encoding="utf-8"))
                        ),
                    ]:
                        self.assertEqual(len(configurations), 1)
                        self.assertEqual(configurations[0].to_dict(), expected)

    def test_invalid_configuration_uses_library_error(self):
        specification = self.specification()
        del specification["currency"]
        with self.assertRaisesRegex(qs.QuantSupportError, "currency"):
            qs.CreditCurveConfiguration.from_dict(specification)

    def test_optional_credit_curves_preserve_existing_positional_arguments(self):
        quotes, curves = self.market()
        contexts = [
            qs.PricingContext(quotes, curves),
            qs.PricingContext(quotes, curves, credit_curves=None),
            qs.PricingContext(quotes, curves, credit_curves=[]),
        ]
        for context in contexts:
            self.assertEqual(context.credit_curve_configurations, [])
            with context:
                self.assertGreater(
                    context.curve("SOFR").discount_factor("2027-02-24"), 0.0
                )
        with qs.PricingContext(
            quotes,
            curves,
            None,
            None,
            None,
            None,
            None,
            None,
            qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
            None,
            qs.Level.Bid,
        ) as context:
            self.assertEqual(context.quote_level, qs.Level.Bid)
            self.assertEqual(context.credit_curve_configurations, [])

    def test_bootstrapped_credit_curve_prices_cds_with_quote_sensitivity(self):
        instrument = qs.CreditDefaultSwap(
            "CLIENT-A-CDS",
            self.reference_date,
            "2031-02-24",
            0.01,
            "USD",
            {"Credit": "CLIENT-A"},
            "SOFR",
        )
        trade = qs.Trade(instrument, self.reference_date, notional=1_000_000)
        with self.make_context() as context:
            expected = qs.CreditCurveConfiguration.from_dict(
                self.specification()
            ).to_dict()
            self.assertEqual(context.credit_curve_configurations[0].to_dict(), expected)
            result = context.evaluate(
                trade, [qs.Request.Value, qs.Request.Sensitivities]
            )
            self.assertTrue(math.isfinite(result.price))
            self.assertGreater(abs(result.price), 1.0)
            risks = result.sensitivities.set_index("pillar")["value"]
            self.assertTrue(
                all(identifier in risks.index for identifier in self.cds_quotes)
            )
            sensitivity = float(risks[self.cds_quotes[-1]])
            self.assertGreater(abs(sensitivity), 1.0)
        bump = 1e-5
        prices = []
        for shock in [bump, -bump]:
            with (
                self.make_context() as context,
                qs.Scenario(
                    shocks=[
                        qs.Shock.exact(
                            identifier=self.cds_quotes[-1],
                            value=shock,
                            shock_type=qs.ScenarioType.Absolute,
                        )
                    ]
                ),
            ):
                prices.append(context.evaluate(trade).price)
        finite_difference = (prices[0] - prices[1]) / (2 * bump)
        self.assertAlmostEqual(
            sensitivity,
            finite_difference,
            delta=max(0.1, abs(finite_difference) * 0.01),
        )

    def test_missing_credit_quote_fails_during_bootstrap(self):
        missing = "Cds_CLIENT-A_USD_10Y"
        specification = dict(self.specification(), quotes=[missing])
        with (
            self.assertRaisesRegex(qs.QuantSupportError, missing),
            self.make_context(specification=specification) as context,
        ):
            context.initialize()

    def swap_netting_set(self, fixed_rate):
        swap = qs.Swap(
            "CLIENT-A-SWAP",
            self.reference_date,
            "2031-02-24",
            1_000_000,
            fixed_rate,
            "USD",
            "SOFR",
        )
        trade = qs.Trade(swap, self.reference_date, qs.Side.ShortPay)
        csa = qs.CsaTerms("SOFR", "USD", 0.01, 0.4, credit_index={"Credit": "CLIENT-A"})
        return qs.NettingSet("CLIENT-A", [trade], csa)

    @staticmethod
    def xva_config(parameter_source):
        return qs.XvaConfig.from_dict(
            {
                "model_configs": [
                    {
                        "market_index": "SOFR",
                        "lambda": 0.05,
                        "parameter_source": parameter_source,
                    }
                ],
                "n_paths": 8,
                "seed": 42,
                "frequency": "Annual",
            }
        )

    @staticmethod
    def cva(result):
        values = result.xva_values.set_index(["netting_set", "measure"])
        return float(values.loc[("CLIENT-A", "CVA"), "value"])

    def bumped_cva_derivative(self, context, config, netting_set, pillar, bump):
        """Rebuild the market on both sides using the same simulated draws."""
        values = []
        for shift in (bump, -bump):
            shock = qs.Shock.exact(pillar, shift, qs.ScenarioType.Absolute)
            with qs.Scenario([shock]):
                values.append(self.cva(context.run_xva(config, [netting_set])))
        return (values[0] - values[1]) / (2 * bump)

    def test_xva_flat_spreads_accrue_on_the_system_curve_day_count(self):
        quotes = qs.QuoteStore.from_dict(
            {
                "reference_date": self.reference_date,
                "quotes": [
                    {"identifier": f"DiscountFactor_USD_SOFR_{tenor}", "mid": 1.0}
                    for tenor in ("1Y", "2Y")
                ],
            }
        )
        principal = 100_000.0
        deposit = qs.FixedRateDeposit(
            "DEPOSIT", self.reference_date, "2028-02-24", principal, 0.0, "USD", "SOFR"
        )
        trade = qs.Trade(deposit, self.reference_date)
        recovery = 0.4
        credit_spread = 0.012
        funding_spread = 0.005
        terms = qs.CsaTerms("SOFR", "USD", credit_spread, recovery, funding_spread)
        agreement = qs.NettingSet("CLIENT-A", [trade], terms)
        config = self.xva_config({"Fixed": {"sigma": 0.0}})
        policy = qs.SingleCurveCSADiscountPolicy("USD", "SOFR")

        # With zero rates and volatility the first annual observation sees the
        # full principal. The second falls on maturity, after repayment.
        for basis, years in [("Actual360", 365 / 360), ("Actual365", 1.0)]:
            curve = qs.CurveConfiguration(
                "SOFR", quotes.identifiers(), basis, "LogLinear"
            )
            with (
                self.subTest(basis=basis),
                qs.PricingContext(quotes, [curve], csa_policy=policy) as context,
            ):
                result = context.run_xva(config, [agreement])
                values = result.xva_values.set_index("measure")["value"]
                loss_given_default = 1.0 - recovery
                hazard = credit_spread / loss_given_default
                default_probability = 1.0 - math.exp(-hazard * years)
                self.assertAlmostEqual(
                    values["CVA"], principal * loss_given_default * default_probability
                )
                self.assertAlmostEqual(
                    values["FVA"], principal * funding_spread * years
                )

    def test_xva_separates_survival_derivatives_from_cds_cs01(self):
        netting_set = self.swap_netting_set(fixed_rate=0.02)
        config = self.xva_config({"Fixed": {"sigma": 0.01}})
        with self.make_context() as context:
            base = context.run_xva(config, [netting_set])
            projected = context.run_xva(config, [netting_set], include_cs01=True)
            self.assertTrue(base.cs01.empty)
            self.assertGreater(self.cva(base), 0.0)
            self.assertAlmostEqual(self.cva(projected), self.cva(base))
            parameters = projected.sensitivities.set_index("parameter")["value"]
            survival = parameters.filter(regex=r"^CLIENT-A\.CVA\.survival_per_unit\.")
            self.assertEqual(len(survival), len(self.cds_quotes))
            self.assertGreater(survival.abs().sum(), 1.0)
            self.assertNotIn("CLIENT-A.CVA.credit_spread", parameters.index)

            risk = projected.cs01.set_index("quote")
            self.assertCountEqual(risk.index, self.cds_quotes)
            self.assertEqual(set(risk.netting_set), {"CLIENT-A"})
            self.assertEqual(set(risk.currency), {"USD"})
            pillar = self.cds_quotes[-1]
            derivative = self.bumped_cva_derivative(
                context, config, netting_set, pillar, bump=1e-5
            )
            per_bp = derivative * 1e-4
            self.assertGreater(abs(per_bp), 0.01)
            self.assertAlmostEqual(
                risk.loc[pillar, "amount_per_bp"], per_bp, delta=abs(per_bp) * 1e-4
            )

    def test_xva_caplet_quote_risk_matches_full_recalibration(self):
        # A 4.3% strike uses the 4% and 5% nodes. Each earlier expiry also
        # changes the variance carried into the next calibration interval.
        caplet = "CapletFloorlet_USD_SOFR_3M"
        volatilities = {
            f"{caplet}_{expiry}_Absolute_{strike}_Straddle_Black": volatility
            for expiry, volatility in [("1Y", 0.20), ("2Y", 0.25), ("3Y", 0.30)]
            for strike in (0.03, 0.04, 0.05)
        }
        calibration = {
            "source": {"Surface": {"market_index": "SOFR"}},
            "calibration_basket": {"strike": {"Absolute": 0.043}},
        }
        config = self.xva_config({"Calibrated": calibration})
        netting_set = self.swap_netting_set(fixed_rate=0.04)
        with self.make_context(caplet_volatilities=volatilities) as context:
            result = context.run_xva(config, [netting_set])
            self.assertGreater(self.cva(result), 0.0)
            risk = result.sensitivities.set_index("parameter")["value"]
            # Funding spread is zero, so CVA is the only adjustment with quote risk.
            active_nodes = 0
            for pillar in volatilities:
                with self.subTest(pillar=pillar):
                    derivative = self.bumped_cva_derivative(
                        context, config, netting_set, pillar, bump=1e-4
                    )
                    if abs(derivative) > 1e-8:
                        active_nodes += 1
                    self.assertAlmostEqual(
                        risk.get(pillar, 0.0),
                        derivative,
                        delta=max(1e-8, abs(derivative) * 1e-3),
                    )
            self.assertEqual(active_nodes, 6)


if __name__ == "__main__":
    unittest.main()
