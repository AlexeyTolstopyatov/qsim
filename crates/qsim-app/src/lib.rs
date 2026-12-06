use thiserror::Error;

use qsim_core::backend::Counts;
use qsim_core::backend::ExecContract;
use qsim_core::backend::ExecRequest;
use qsim_core::backend::RunOptions;
use qsim_json::JsonError;
use qsim_json::counts_to_json;
use qsim_json::parse_v1_str;
use qsim_roqoqo::exec::RoqoqoContract;
use qsim_svex::StatevectorContract;

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Json(#[from] JsonError),

    #[error(transparent)]
    Backend(#[from] qsim_core::backend::BackendError),
}

#[derive(Clone, Debug)]
pub struct SimulationResult {
    pub counts: Counts,
    pub shots: u64,
}

impl SimulationResult {
    pub fn counts_json(&self) -> serde_json::Value {
        counts_to_json(&self.counts)
    }
}

pub fn simulate_v1(
    input: &str,
    shots_override: Option<u64>,
    seed: Option<u64>,
) -> Result<SimulationResult, AppError> {
    let parsed = parse_v1_str(input)?;
    let shots = shots_override.unwrap_or(parsed.shots);
    let sim = StatevectorContract::default();
    let req = ExecRequest {
        circuit: &parsed.circuit,
        options: RunOptions {
            shots,
            seed,
            include_statevector: false,
        },
    };
    let result = sim.run(req)?;
    Ok(SimulationResult {
        counts: result.counts,
        shots,
    })
}

pub fn roqoqo_v1(
    input: &str,
    shots_override: Option<u64>,
    seed: Option<u64>,
) -> Result<SimulationResult, AppError> {
    let parsed = parse_v1_str(input)?;
    let shots = shots_override.unwrap_or(parsed.shots);
    let sim = RoqoqoContract::default();
    let req = ExecRequest {
        circuit: &parsed.circuit,
        options: RunOptions {
            seed,
            shots,
            include_statevector: false,
        }
    };
    let result = sim.run(req)?;

    Ok(SimulationResult {
        counts: result.counts,
        shots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_CIRCUIT: &str = r#"{
      "qNum": 2,
      "shots": 1000,
      "qStates":[0,0,0],
      "gates": [
        {"operation": "x", "qbits": [{"target": 0}]},
        {"operation": "x", "qbits": [{"target": 1}]},
        {"operation": "h", "qbits": [{"target": 0}]},
        {"operation": "x", "qbits": [{"target": 1, "control": [0]}]},
        {"operation": "Measure", "qbits": [{"control": [0, 1]}]}
      ]
    }"#;

    #[test]
    fn fixture_produces_bell_like_counts() {
        let outcome = simulate_v1(TEST_CIRCUIT, None, Some(42)).unwrap();
        assert_eq!(outcome.shots, 1000);
        assert_eq!(outcome.counts.total(), 1000);
        // x x h cx
        let keys: Vec<&str> = outcome.counts.0.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["01", "10"]);
        let json = outcome.counts_json();
        assert!(json.get("01").is_some() && json.get("10").is_some());
    }

    #[test]
    fn shots_override_wins() {
        let outcome = simulate_v1(TEST_CIRCUIT, Some(10), Some(1)).unwrap();
        assert_eq!(outcome.shots, 10);
        assert_eq!(outcome.counts.total(), 10);
    }

    #[test]
    fn unknown_operation_is_an_error() {
        let input = r#"
        {
            "qNum": 1,
            "shots": 1,
            "gates": [
                {
                    "operation": "foo",
                    "qbits": [
                        {"target": 0}
                    ]
                }
            ]
        }"#;
        let err = simulate_v1(input, None, None).unwrap_err();
        assert!(matches!(
            err,
            AppError::Json(JsonError::UnsupportedOperation { .. })
        ));
    }

    #[test]
    fn roqoqo_backend() {
        let outcome = roqoqo_v1(TEST_CIRCUIT, Some(10), Some(1));

        match outcome
        {
            Ok(o) => {
                assert_eq!(o.shots, 10);
                assert_eq!(o.counts.total(), 10);
            },
            Err(e) => {
                eprintln!("{:?}", e);
                assert!(false);
            }
        }
    }
}
