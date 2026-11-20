//! The model for maintaining global experiment state.

use std::collections::HashSet;

use onboarding::ChooseHowToStartExperimentArm;
#[cfg(test)]
pub use tests::TestModel;
use warpui::{Entity, ModelContext, SingletonEntity};

use super::ServerExperiment;

/// A global model for maintaining server-side experiment state.
pub struct ServerExperiments {
    /// The latest-known set of server-side enabled experiments.
    latest: HashSet<ServerExperiment>,
}

impl ServerExperiments {
    /// Creates a new [`ServerExperiments`] model and seeds it with
    /// the provided `cached` experiment state.
    pub fn new_from_cache(cached: Vec<ServerExperiment>, ctx: &mut ModelContext<Self>) -> Self {
        let mut model = Self {
            latest: HashSet::new(),
        };
        model.apply_latest_state(cached, ctx);
        model
    }

    /// Updates the model with the latest server-side state.
    ///
    /// Assumes the set of provided [`ServerExperiment`]s are unambiguous;
    /// that is, there are not two arms enabled for the same experiment group.
    pub fn apply_latest_state(
        &mut self,
        incoming: Vec<ServerExperiment>,
        ctx: &mut ModelContext<Self>,
    ) {
        // Dedup the set of experiments.
        let incoming = HashSet::from_iter(incoming);

        // For every experiment that the client isn't already part of,
        // perform the necessary logic to add them.
        for experiment in incoming.difference(&self.latest) {
            experiment.on_added_to(ctx);
        }

        {
            self.latest = incoming;
        }
        ctx.emit(Event::ExperimentsUpdated);
    }

    /// Returns true iff the `experiment` is enabled.
    pub fn is_experiment_enabled(&self, experiment: &ServerExperiment) -> bool {
        self.latest.contains(experiment)
    }

    /// The user's arm in the onboarding "Choose how to start" option-count
    /// experiment.
    ///
    /// Ineligible users receive neither arm; malformed state carrying both
    /// fails closed rather than guessing. Both cases resolve to `Unassigned`,
    /// which renders the safe two-option layout.
    pub fn choose_how_to_start_experiment_arm(&self) -> ChooseHowToStartExperimentArm {
        let control =
            self.is_experiment_enabled(&ServerExperiment::OnboardingChooseHowToStartControl);
        let experiment =
            self.is_experiment_enabled(&ServerExperiment::OnboardingChooseHowToStartExperiment);
        match (control, experiment) {
            (true, false) => ChooseHowToStartExperimentArm::Control,
            (false, true) => ChooseHowToStartExperimentArm::Experiment,
            _ => ChooseHowToStartExperimentArm::Unassigned,
        }
    }
}

pub enum Event {
    ExperimentsUpdated,
}

impl Entity for ServerExperiments {
    type Event = Event;
}

impl SingletonEntity for ServerExperiments {}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
