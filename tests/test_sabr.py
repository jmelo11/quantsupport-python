"""SABR smiles, SABR volatility markets, and the Black/Bachelier swaption pricer."""

import math
import unittest

import quantsupport as qs

REFERENCE = qs.Date(2026, 2, 24)
SWAPTION_NODES = {
    "Swaption_USD_SOFR_1Y_5Y_ATM_Normal": 0.0090,
    "SabrRho_Swaption_USD_SOFR_1Y_5Y": -0.25,
    "SabrNu_Swaption_USD_SOFR_1Y_5Y": 0.45,
    "Swaption_USD_SOFR_2Y_5Y_ATM_Normal": 0.0095,
    "SabrRho_Swaption_USD_SOFR_2Y_5Y": -0.15,
    "SabrNu_Swaption_USD_SOFR_2Y_5Y": 0.35,
}
FLAT_SWAPTION_QUOTE = "Swaption_USD_SOFR_1Y_5Y_Absolute_0.03_Normal"
CAPLET_NODES = {
    "CapletFloorlet_USD_SOFR_3M_1Y_ATM_Straddle_Normal": 0.0085,
    "SabrRho_CapletFloorlet_USD_SOFR_3M_1Y": -0.2,
    "SabrNu_CapletFloorlet_USD_SOFR_3M_1Y": 0.5,
}
FLAT_CAPLET_QUOTE = "CapletFloorlet_USD_SOFR_3M_1Y_Absolute_0.03_Straddle_Normal"
FX_NODES = {
    "FxCall_EURUSD_6M_ATM": 0.09,
    "SabrRho_FxOption_EURUSD_6M": -0.2,
    "SabrNu_FxOption_EURUSD_6M": 0.8,
    "FxCall_EURUSD_1Y_ATM": 0.10,
    "SabrRho_FxOption_EURUSD_1Y": -0.3,
    "SabrNu_FxOption_EURUSD_1Y": 0.6,
}


def quote_store(observations):
    quotes = [
        {"identifier": f"ZeroRate_USD_SOFR_{tenor}", "mid": 0.03}
        for tenor in ["0D", "30Y"]
    ]
    quotes += [
        {"identifier": f"ZeroRate_EUR_COLL:EUR/USD_{tenor}", "mid": 0.02}
        for tenor in ["0D", "30Y"]
    ]
    quotes += [
        {"identifier": identifier, "mid": value}
        for identifier, value in observations.items()
    ]
    return qs.QuoteStore.from_dict({"reference_date": str(REFERENCE), "quotes": quotes})


def curves():
    return [
        qs.CurveConfiguration(
            market_index=index,
            day_counter="Actual365",
            interpolator="Linear",
            quotes=[f"ZeroRate_{currency}_{label}_{tenor}" for tenor in ["0D", "30Y"]],
        )
        for currency, index, label in [
            ("USD", qs.MarketIndex.SOFR, "SOFR"),
            ("EUR", qs.MarketIndex.collateral("EUR", "USD"), "COLL:EUR/USD"),
        ]
    ]


def sabr_configuration(kind, market_index, volatility_type, beta, quotes):
    return kind.from_dict(
        {
            "market_index": market_index,
            "volatility_type": volatility_type,
            "smile_model": {"Sabr": {"beta": beta, "shift": 0.0}},
            "extrapolation_policy": "Flat",
            "quotes": list(quotes),
        }
    )


def flat_configuration(kind, market_index, volatility_type, quote):
    return kind.from_dict(
        {
            "market_index": market_index,
            "volatility_type": volatility_type,
            "extrapolation_policy": "Flat",
            "quotes": [quote],
        }
    )


def context(observations, surfaces=(), cubes=(), pricers=(), fx=None):
    return qs.PricingContext(
        quote_store(observations),
        curves(),
        fx=fx,
        volatility_surfaces=list(surfaces),
        volatility_cubes=list(cubes),
        pricer_configurations=list(pricers),
        csa_policy=qs.SingleCurveCSADiscountPolicy("USD", "SOFR"),
    )


BLACK_CLOSED_FORM = qs.PricerConfiguration.from_dict(
    {"instrument_type": "EuropeanSwaption", "pricer": "BlackClosedForm"}
)


def swaption(strike, swaption_type="Payer"):
    return qs.EuropeanSwaption(
        "SWPT",
        REFERENCE + "1Y",
        REFERENCE + "6Y",
        strike,
        1_000_000,
        "USD",
        "SOFR",
        swaption_type=swaption_type,
    )


class SabrFunctionTests(unittest.TestCase):
    def test_matches_quantlib_lognormal_reference(self):
        # QuantLib 1.41 sabrVolatility(1.10, 1.25, 1.0, 0.12, 1.0, 0.6, -0.4).
        volatility = qs.sabr_volatility(
            1.25, 1.10, 1.0, 0.12, 1.0, -0.4, 0.6, volatility_type="Black"
        )
        self.assertAlmostEqual(volatility, 0.14182083420180008, places=13)

    def test_alpha_inversion_round_trips_for_both_conventions(self):
        for volatility_type, atm, forward, beta in [
            (qs.VolatilityType.Normal, 0.009, -0.002, 0.0),
            ("Normal", 0.009, 0.03, 0.5),
            ("Black", 0.25, 0.03, 0.5),
            ("black", 0.11, 1.25, 1.0),
        ]:
            with self.subTest(volatility_type=volatility_type, beta=beta):
                alpha = qs.sabr_alpha_from_atm(
                    atm, forward, 2.0, beta, -0.3, 0.6, volatility_type=volatility_type
                )
                self.assertGreater(alpha, 0.0)
                self.assertAlmostEqual(
                    qs.sabr_volatility(
                        forward, forward, 2.0, alpha, beta, -0.3, 0.6, volatility_type
                    ),
                    atm,
                    places=14,
                )

    def test_normal_beta_zero_smile_depends_only_on_strike_offset(self):
        values = {
            round(
                qs.sabr_volatility(forward, forward + 0.01, 1.0, 0.008, 0.0, -0.3, 0.5),
                15,
            )
            for forward in [-0.01, 0.0, 0.03]
        }
        self.assertEqual(len(values), 1)

    def test_shift_and_invalid_inputs(self):
        shifted = qs.sabr_volatility(
            -0.002, 0.001, 1.0, 0.05, 0.5, 0.0, 0.3, volatility_type="Black", shift=0.03
        )
        self.assertGreater(shifted, 0.0)
        with self.assertRaises(qs.QuantSupportValueError):
            qs.sabr_volatility(-0.002, 0.001, 1.0, 0.05, 0.5, 0.0, 0.3, "Black")
        for alpha, beta, rho, nu in [
            (0.0, 0.5, 0.0, 0.3),
            (0.1, 1.5, 0.0, 0.3),
            (0.1, 0.5, 1.0, 0.3),
            (0.1, 0.5, 0.0, -0.3),
        ]:
            with self.subTest(alpha=alpha, beta=beta, rho=rho, nu=nu):
                with self.assertRaises(qs.QuantSupportValueError):
                    qs.sabr_volatility(0.03, 0.03, 1.0, alpha, beta, rho, nu)
        with self.assertRaises(qs.QuantSupportValueError):
            qs.sabr_volatility(0.03, 0.03, 1.0, 0.01, 0.0, 0.0, 0.3, "Lognormal")


class SabrMarketTests(unittest.TestCase):
    def test_configuration_round_trips_smile_model(self):
        configuration = sabr_configuration(
            qs.VolatilityCubeConfiguration, "SOFR", "Normal", 0.0, SWAPTION_NODES
        )
        data = configuration.to_dict()
        self.assertEqual(data["smile_model"], {"Sabr": {"beta": 0.0, "shift": 0.0}})
        self.assertEqual(qs.VolatilityCubeConfiguration.from_dict(data).to_dict(), data)
        legacy = qs.VolatilitySurfaceConfiguration.from_dict(
            {"market_index": "SOFR", "quotes": []}
        )
        self.assertEqual(legacy.to_dict()["smile_model"], "Interpolated")
        with self.assertRaises(qs.QuantSupportValueError):
            qs.VolatilityCubeConfiguration.from_dict(
                {"market_index": "SOFR", "quotes": [], "smile_model": {"Sabr": {}}}
            )

    def test_black_closed_form_swaption_reprices_atm_and_shows_skew(self):
        sabr = context(
            SWAPTION_NODES,
            cubes=[
                sabr_configuration(
                    qs.VolatilityCubeConfiguration,
                    "SOFR",
                    "Normal",
                    0.0,
                    SWAPTION_NODES,
                )
            ],
            pricers=[BLACK_CLOSED_FORM],
        )
        flat = context(
            {FLAT_SWAPTION_QUOTE: 0.0090},
            cubes=[
                flat_configuration(
                    qs.VolatilityCubeConfiguration,
                    "SOFR",
                    "Normal",
                    FLAT_SWAPTION_QUOTE,
                )
            ],
            pricers=[BLACK_CLOSED_FORM],
        )
        with sabr:
            forward = sabr.evaluate(
                qs.Trade(swaption(0.03), REFERENCE), ["FairRate(0)"]
            ).fair_rate
        self.assertTrue(0.02 < forward < 0.04)

        def price(market, strike, swaption_type):
            with market:
                return market.evaluate(
                    qs.Trade(swaption(strike, swaption_type), REFERENCE)
                ).price

        payer = price(sabr, forward, "Payer")
        self.assertAlmostEqual(payer, price(sabr, forward, "Receiver"), places=6)
        self.assertAlmostEqual(payer, price(flat, forward, "Payer"), places=6)
        # Negative rho raises low-strike volatility above the ATM level.
        low = forward - 0.01
        self.assertGreater(price(sabr, low, "Receiver"), price(flat, low, "Receiver"))

        with sabr:
            result = sabr.evaluate(
                qs.Trade(swaption(forward + 0.005), REFERENCE),
                ["Value", "Sensitivities"],
            )
        sensitivities = result.sensitivities
        exposures = dict(zip(sensitivities["pillar"], sensitivities["value"]))
        for label in [
            "Swaption_USD_SOFR_1Y_5Y_ATM_Normal",
            "SabrRho_Swaption_USD_SOFR_1Y_5Y",
            "SabrNu_Swaption_USD_SOFR_1Y_5Y",
        ]:
            with self.subTest(label=label):
                self.assertIn(label, exposures)
                self.assertNotEqual(exposures[label], 0.0)

    def test_normal_sabr_caplet_surface_reprices_atm(self):
        def caplet_price(observations, surface):
            market = context(observations, surfaces=[surface])
            caplet = qs.CapletFloorlet(
                "CAPLET",
                REFERENCE + "1Y",
                REFERENCE + "1Y",
                REFERENCE + "15M",
                REFERENCE + "15M",
                "ATM",
                "USD",
                "SOFR",
                "Caplet",
            )
            with market:
                trade = qs.Trade(caplet, REFERENCE, notional=1_000_000)
                return market.evaluate(trade).price

        sabr = caplet_price(
            CAPLET_NODES,
            sabr_configuration(
                qs.VolatilitySurfaceConfiguration, "SOFR", "Normal", 0.0, CAPLET_NODES
            ),
        )
        flat = caplet_price(
            {FLAT_CAPLET_QUOTE: 0.0085},
            flat_configuration(
                qs.VolatilitySurfaceConfiguration, "SOFR", "Normal", FLAT_CAPLET_QUOTE
            ),
        )
        self.assertGreater(sabr, 0.0)
        self.assertAlmostEqual(sabr, flat, places=6)

    def test_fx_sabr_surface_reprices_atm_forward_and_reports_parameter_risk(self):
        fx = qs.FxStore()
        fx.add("EUR", "USD", 1.10)
        pair = {"FxPair": {"base": "EUR", "quote": "USD"}}
        flat_quote = "FxCall_EURUSD_1Y_Absolute_1.1"

        def evaluate(observations, surface, strike, requests=("Value",)):
            market = context(observations, surfaces=[surface], fx=fx)
            option = qs.FxOption(
                "EURUSD", REFERENCE + "1Y", strike, "Call", "EUR", "USD"
            )
            with market:
                return market.evaluate(qs.Trade(option, REFERENCE), list(requests))

        sabr = sabr_configuration(
            qs.VolatilitySurfaceConfiguration, pair, "Black", 1.0, FX_NODES
        )
        flat = flat_configuration(
            qs.VolatilitySurfaceConfiguration, pair, "Black", flat_quote
        )
        # Garman-Kohlhagen forward with 2% EUR and 3% USD continuous zero rates.
        forward = 1.10 * math.exp(0.03 - 0.02)
        self.assertAlmostEqual(
            evaluate(FX_NODES, sabr, forward).price,
            evaluate({flat_quote: 0.10}, flat, forward).price,
            places=9,
        )
        result = evaluate(FX_NODES, sabr, 1.25, ("Value", "Sensitivities"))
        labels = set(result.sensitivities["pillar"])
        self.assertTrue(
            {"FxCall_EURUSD_1Y_ATM", "SabrRho_FxOption_EURUSD_1Y", "EUR/USD"} <= labels
        )


class ZeroBasisCollateralTests(unittest.TestCase):
    QUOTES = {
        "FixedRateDeposit_USD_SOFR_1D": 0.0365,
        "FixedRateDeposit_EUR_ESTR_1D": 0.0193,
        "OIS_USD_SOFR_1Y": 0.0360,
        "OIS_USD_SOFR_5Y": 0.0345,
        "OIS_EUR_ESTR_1Y": 0.0205,
        "OIS_EUR_ESTR_5Y": 0.0225,
        "FxCall_EURUSD_1Y_ATM": 0.075,
        "SabrRho_FxOption_EURUSD_1Y": -0.18,
        "SabrNu_FxOption_EURUSD_1Y": 0.70,
    }

    def market(self, csa):
        quotes = qs.QuoteStore.from_dict(
            {
                "reference_date": str(REFERENCE),
                "quotes": [{"identifier": k, "mid": v} for k, v in self.QUOTES.items()],
            }
        )
        curves = [
            qs.CurveConfiguration(
                market_index=index,
                day_counter="Actual360",
                quotes=[key for key in self.QUOTES if f"_{label}_" in key],
            )
            for index, label in [
                (qs.MarketIndex.SOFR, "SOFR"),
                (qs.MarketIndex.ESTR, "ESTR"),
            ]
        ]
        surface = sabr_configuration(
            qs.VolatilitySurfaceConfiguration,
            {"FxPair": {"base": "EUR", "quote": "USD"}},
            "Black",
            1.0,
            [key for key in self.QUOTES if "EURUSD" in key],
        )
        fx = qs.FxStore.from_dict([{"base": "EUR", "quote": "USD", "rate": 1.085}])
        return qs.PricingContext(
            quotes, curves, fx=fx, volatility_surfaces=[surface], csa_policy=csa
        )

    def test_policy_round_trips_collateral_curves(self):
        policy = qs.SingleCurveCSADiscountPolicy(
            "USD", "SOFR", collateral_curves={qs.Currency.EUR: "ESTR"}
        )
        self.assertEqual(
            policy.collateral_curves, [(qs.Currency.EUR, qs.MarketIndex.ESTR)]
        )
        data = policy.to_dict()
        self.assertEqual(data["collateral_curves"], {"EUR": "ESTR"})
        restored = qs.SingleCurveCSADiscountPolicy.from_dict(data)
        self.assertEqual(restored.collateral_curves, policy.collateral_curves)

    def test_foreign_ois_curve_discounts_fx_option_at_zero_basis(self):
        with self.assertRaisesRegex(qs.QuantSupportError, "COLL:EUR/USD"):
            with self.market(qs.SingleCurveCSADiscountPolicy("USD", "SOFR")) as market:
                market.curve("ESTR")
        csa = qs.SingleCurveCSADiscountPolicy(
            "USD", "SOFR", collateral_curves={"EUR": "ESTR"}
        )
        market = self.market(csa)
        expiry = REFERENCE + "1Y"
        with market:
            self.assertEqual(market.csa_policy.collateral_curves, csa.collateral_curves)
            usd = market.curve("SOFR").discount_factor(expiry)
            forward = 1.085 * market.curve("ESTR").discount_factor(expiry) / usd
            call = qs.FxOption("ATM", expiry, forward, "Call", "EUR", "USD")
            result = market.evaluate(
                qs.Trade(call, REFERENCE), ["Value", "Sensitivities"]
            )
        # Black ATM call with the quoted 7.5% ATM volatility, ACT/360 option time.
        width = 0.075 * math.sqrt(365.0 / 360.0)
        expected = usd * forward * math.erf(width / (2.0 * math.sqrt(2.0)))
        self.assertAlmostEqual(result.price, expected, places=12)
        self.assertIn("OIS_EUR_ESTR_1Y", set(result.sensitivities["pillar"]))


if __name__ == "__main__":
    unittest.main()
