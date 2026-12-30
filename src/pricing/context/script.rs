//! Resolve the rate models and market inputs for a dated Python payoff.

use std::collections::HashMap;

use pyo3::PyResult;
use quantsupport::{
    ad::Recorded,
    indices::marketindex::MarketIndex,
    models::{
        lgm::lgmmarketmodelbuilder::LGMMarketModelBuilder, modelconfiguration::ModelConfiguration,
    },
    scripting::runtime::ScriptEngine,
};

use crate::{
    common::{conversion::qs_err, errors::invalid_value},
    instruments::scripting::ScriptedProduct,
    pricing::context::PricingContext,
};

type RateModels = Vec<(MarketIndex, ModelConfiguration)>;

impl PricingContext {
    /// Explicit script inputs override simulation settings, which override pricer defaults.
    fn script_models(
        &self,
        script: &ScriptedProduct,
        discount_index: &MarketIndex,
    ) -> PyResult<RateModels> {
        let mut assignments = HashMap::new();
        for configuration in self.inner.pricer_configurations() {
            for definition in self.inner.curve_configurations() {
                let index = definition.market_index();
                if let Some(model) = configuration.model(index) {
                    if model.is_rate_model() {
                        assignments.insert(index.clone(), model.clone());
                    }
                }
            }
        }
        for configuration in self.inner.simulation_configurations() {
            if configuration.model().is_rate_model() {
                assignments.insert(
                    configuration.market_index().clone(),
                    configuration.model().clone(),
                );
            }
        }
        for configuration in script.models() {
            assignments.insert(
                configuration.market_index().clone(),
                configuration.model().clone(),
            );
        }
        if !assignments.contains_key(discount_index) {
            return Err(invalid_value(format!(
                "no rate model configured for script discount index '{discount_index}'; supply script.models or context model configurations",
            )));
        }
        let mut assignments: Vec<_> = assignments.into_iter().collect();
        assignments.sort_by_key(|(index, _)| index.to_string());
        Ok(assignments)
    }

    /// Simulates a dated payoff using the discount curve's time basis for every rate factor.
    ///
    /// # Errors
    /// Propagates missing market inputs, model calibration errors and script evaluation failures.
    pub fn price_script(
        &self,
        script: &ScriptedProduct,
        n_paths: usize,
        seed: u64,
    ) -> PyResult<HashMap<String, f64>> {
        let discount_index = match script.discount_index() {
            Some(index) => index.clone(),
            None if script.currency() == self.inner.base_currency() => {
                self.inner.base_index().clone()
            }
            None => {
                return Err(invalid_value(
                    "scripts outside the context base currency require an explicit discount_index",
                ));
            }
        };
        let assignments = self.script_models(script, &discount_index)?;
        let builder = LGMMarketModelBuilder::from_assignments(
            &self.market_view()?,
            self.inner.quote_level(),
            script.currency(),
            &discount_index,
            &assignments,
            &[],
        )
        .map_err(qs_err)?;
        let engine = ScriptEngine::new(
            script.event_stream()?,
            self.inner.evaluation_date(),
            script.currency(),
            discount_index,
        )
        .map_err(qs_err)?;
        builder
            .with_recorded_model(n_paths, seed, Recorded::constant, |mut model, _| {
                engine.evaluate(model.as_mut(), script.result_variable())
            })
            .map_err(qs_err)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use quantsupport::prelude::{
        DayCounter, Frequency, GaussianRateModelParameters, MarketIndex, ModelConfiguration,
        ParameterSource, Period, PricingContext as NativeContext, SimulationConfiguration,
        TimeUnit,
    };
    use serde_json::from_str;

    use crate::{instruments::scripting::ScriptedProduct, pricing::context::PricingContext};

    #[test]
    fn a_script_override_leaves_the_context_rate_model_unchanged() -> Result<(), Box<dyn Error>> {
        let simulation = SimulationConfiguration::new(
            MarketIndex::ESTR,
            ModelConfiguration::LGM {
                lambda: 0.03,
                parameter_source: ParameterSource::Fixed(GaussianRateModelParameters::new(0.01)),
            },
            64,
            42,
            Period::new(1, TimeUnit::Years),
            Frequency::Monthly,
            DayCounter::Actual365,
        );
        let base = NativeContext::new().with_simulation_configurations(vec![simulation]);
        let context = PricingContext::from_snapshot_context(base, None);
        let script: ScriptedProduct = from_str(
            r#"{
            "currency": "EUR",
            "events": [{"date": "2026-04-15", "code": "payoff = 100;"}],
            "models": [{
                "market_index": "ESTR",
                "model": {"Lgm": {"lambda": 0.08, "parameter_source": {"Fixed": {"sigma": 0.02}}}}
            }]
        }"#,
        )?;
        let models = context.script_models(&script, &MarketIndex::ESTR)?;
        assert_eq!(models.len(), 1);
        assert!(matches!(
            models[0].1,
            ModelConfiguration::LGM { lambda: 0.08, .. }
        ));
        let original = &context.base_context().simulation_configurations()[0];
        assert!(matches!(
            original.model(),
            ModelConfiguration::LGM { lambda: 0.03, .. }
        ));
        Ok(())
    }
}
