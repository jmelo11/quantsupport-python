//! Resolve the rate models and market inputs for a dated Python payoff.
use super::PricingContext;
use crate::{common::conversion::qs_err, instruments::scripting::ScriptedProduct};
use pyo3::PyResult;
use quantsupport::prelude::{
    CalibrationSource, ConstructedElementRequest, DayCounter, LgmMarketModel, LgmRateModel,
    MarketDataProvider, MarketDataRequest, MarketIndex, ModelConfiguration, ParameterSource,
    Recorded, Scalar, ScriptEngine,
};
use std::collections::HashMap;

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
                    if matches!(
                        model,
                        ModelConfiguration::Lgm { .. } | ModelConfiguration::HullWhite { .. }
                    ) {
                        assignments.insert(index.clone(), model.clone());
                    }
                }
            }
        }
        for configuration in self.inner.simulation_configurations() {
            if matches!(
                configuration.model(),
                ModelConfiguration::Lgm { .. } | ModelConfiguration::HullWhite { .. }
            ) {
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
            return Err(crate::common::errors::invalid_value(format!(
                "no rate model configured for script discount index '{discount_index}'; supply script.models or context model configurations",
            )));
        }
        let mut assignments: Vec<_> = assignments.into_iter().collect();
        assignments.sort_by_key(|(index, _)| index.to_string());
        Ok(assignments)
    }

    /// Keep the requested curve references alive until the simulated payoff is evaluated.
    pub(super) fn price_script(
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
                return Err(crate::common::errors::invalid_value(
                    "scripts outside the context base currency require an explicit discount_index",
                ));
            }
        };
        let assignments = self.script_models(script, &discount_index)?;
        let dependencies = market_dependencies(&assignments);
        let view = self.market_view()?;
        let market = view
            .handle_request(
                &MarketDataRequest::default().with_constructed_elements_request(dependencies),
            )
            .map_err(qs_err)?;
        let store = market.constructed_elements();
        let elements = assignments
            .iter()
            .map(|(index, _)| {
                store.discount_curve(index).ok_or_else(|| {
                    crate::common::errors::invalid_value(format!(
                        "no bootstrapped curve for script model '{index}'"
                    ))
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
        let curves: Vec<_> = elements.iter().map(|element| element.curve()).collect();
        let reference_date = self.inner.evaluation_date();
        let day_counter = store
            .discount_curve(&discount_index)
            .ok_or_else(|| {
                crate::common::errors::not_found(format!(
                    "no script discount curve '{discount_index}'"
                ))
            })?
            .curve()
            .day_counter()
            .unwrap_or(DayCounter::Actual365);
        let mut market_model = LgmMarketModel::new(
            script.currency(),
            discount_index.clone(),
            reference_date,
            day_counter,
        )
        .with_n_paths(n_paths)
        .with_seed(seed);
        for (((index, configuration), element), curve) in
            assignments.iter().zip(&elements).zip(&curves)
        {
            let (configuration, mean_reversion) = lgm_configuration(index, configuration)?;
            let plain_curve = element.to_f64_term_structure(day_counter).map_err(qs_err)?;
            let resolved = LgmRateModel::from_configuration(
                &configuration,
                &plain_curve,
                store,
                &view,
                self.inner.quote_level(),
            )
            .map_err(qs_err)?;
            let schedule = resolved
                .sigma_schedule()
                .iter()
                .map(|(time, sigma)| (*time, Recorded::scalar(*sigma)))
                .collect();
            let rate_model =
                LgmRateModel::new_piecewise(Recorded::scalar(mean_reversion), schedule, &**curve)
                    .map_err(qs_err)?;
            market_model.add_curve_model(index.clone(), rate_model);
        }
        ScriptEngine::new(
            script.event_stream()?,
            reference_date,
            script.currency(),
            discount_index,
        )
        .map_err(qs_err)?
        .evaluate(&mut market_model, script.result_variable())
        .map_err(qs_err)
    }
}

/// Calibrated rates also require the volatility surface or cube used by the calibration.
fn market_dependencies(
    assignments: &[(MarketIndex, ModelConfiguration)],
) -> Vec<ConstructedElementRequest> {
    let mut dependencies: Vec<_> = assignments
        .iter()
        .map(|(index, _)| ConstructedElementRequest::DiscountCurve {
            market_index: index.clone(),
        })
        .collect();
    for (_, model) in assignments {
        if let ModelConfiguration::Lgm {
            parameter_source: ParameterSource::Calibrated(configuration),
            ..
        }
        | ModelConfiguration::HullWhite {
            parameter_source: ParameterSource::Calibrated(configuration),
            ..
        } = model
        {
            dependencies.push(match configuration.source() {
                CalibrationSource::Surface { market_index } => {
                    ConstructedElementRequest::VolatilitySurface {
                        market_index: market_index.clone(),
                    }
                }
                CalibrationSource::Cube { market_index } => {
                    ConstructedElementRequest::VolatilityCube {
                        market_index: market_index.clone(),
                    }
                }
            });
        }
    }
    dependencies
}

/// Express Hull–White parameters in the LGM convention used by the simulation engine.
fn lgm_configuration(
    index: &MarketIndex,
    configuration: &ModelConfiguration,
) -> PyResult<(ModelConfiguration, f64)> {
    let configuration = match configuration {
        ModelConfiguration::HullWhite {
            alpha,
            parameter_source,
        } => ModelConfiguration::Lgm {
            lambda: *alpha,
            parameter_source: parameter_source.clone(),
        },
        other => other.clone(),
    };
    let ModelConfiguration::Lgm { lambda, .. } = &configuration else {
        return Err(crate::common::errors::invalid_value(format!(
            "script rate model '{index}' must be Lgm or HullWhite",
        )));
    };
    if !lambda.is_finite() || *lambda < 0.0 {
        return Err(crate::common::errors::invalid_value(
            "rate model mean reversion must be finite and non-negative",
        ));
    }
    let mean_reversion = *lambda;
    Ok((configuration, mean_reversion))
}
