//!
//! Implmenetation of core [ExecContract] for state-vector simulation engine
//! 
//! Application of this submodule will be made @ the server/cli side
//! Tests are placed not there: look ../qsim-app
//! 
use num_complex::Complex64;
use qsim_core::backend::BackendError;
use qsim_core::backend::Caps;
use qsim_core::backend::Counts;
use qsim_core::backend::ExecContract;
use qsim_core::backend::ExecRequest;
use qsim_core::backend::ExecResult;
use qsim_core::circuit::Circuit;
use qsim_core::circuit::Instruction;
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::apply::{apply_operation, new_state, vec_to_string};

#[derive(Clone, Debug)]
pub struct StatevectorContract {
    max_qubits: u32,
}

impl Default for StatevectorContract {
    fn default() -> Self {
        StatevectorContract { max_qubits: 24 }
    }
}

impl StatevectorContract {
    pub fn new(max_qubits: u32) -> Self {
        StatevectorContract { max_qubits }
    }
    ///
    /// Evolution without any changes. Meaning a new complex state vector
    /// for next tests and analysis.
    ///
    /// Circuits with barrier/reset not accepts  
    ///
    pub fn new_statevec(&self, circuit: &Circuit) -> Result<Vec<Complex64>, BackendError> {
        self.check_size(circuit)?;
        for op in circuit.get_instructions() {
            if matches!(op, Instruction::Measure { .. } | Instruction::Reset(_)) {
                return Err(BackendError::Unsupported {
                    backend: self.name(),
                    feature: "Measures and resets in statevector",
                });
            }
        }
        let mut state = new_state(circuit.get_qubit_count());
        let mut rng = StdRng::from_os_rng();
        for op in circuit.get_instructions() {
            apply_operation(&mut state, circuit.get_qubit_count(), op, &mut rng, &mut [])
                .map_err(BackendError::Internal)?;
        }
        Ok(state)
    }

    fn check_size(&self, circuit: &Circuit) -> Result<(), BackendError> {
        if circuit.get_qubit_count() > self.max_qubits {
            return Err(BackendError::Limit {
                backend: self.name(),
                reason: format!(
                    "The limit is {} qubits! The {} qubits is too many.",
                    circuit.get_qubit_count(),
                    self.max_qubits
                ),
            });
        }
        Ok(())
    }

    fn run_once(
        &self,
        circuit: &Circuit,
        rng: &mut StdRng,
    ) -> Result<(Vec<Complex64>, Vec<bool>), BackendError> {
        let mut state = new_state(circuit.get_qubit_count());
        let mut clbits = vec![false; circuit.get_bit_count() as usize];
        for op in circuit.get_instructions() {
            apply_operation(&mut state, circuit
                .get_qubit_count(), op, rng, &mut clbits)
                .map_err(BackendError::Internal)?;
        }
        Ok((state, clbits))
    }
}
///
/// The state vector core execution contract implementation to 
/// present necessary API for next modules. 
///
impl ExecContract for StatevectorContract {
    fn name(&self) -> &'static str {
        "SveX"
    }

    fn caps(&self) -> Caps {
        Caps {
            name: self.name(),
            max_qubits: self.max_qubits,
            supports_mid_circuit_measure: true,
            supports_reset: true,
        }
    }

    fn run(&self, request: ExecRequest<'_>) -> Result<ExecResult, BackendError> {
        let circuit = request.circuit;
        self.check_size(circuit)?;
        let opts = request.options;

        let mut rng = match opts.seed {
            Some(seed) => StdRng::seed_from_u64(seed),
            None => StdRng::from_os_rng(),
        };

        let mut counts = Counts::default();
        let mut last_state = None;
        let mut shots_executed = 0u64;

        for _ in 0..opts.shots {
            let (state, clbits) = self.run_once(circuit, &mut rng)?;
            let key = vec_to_string(&clbits);
            *counts.0.entry(key).or_insert(0) += 1;
            shots_executed += 1;
            if opts.include_statevector {
                last_state = Some(state);
            }
        }

        if opts.shots == 0 {
            let (state, _) = self.run_once(circuit, &mut rng)?;
            if opts.include_statevector {
                last_state = Some(state);
            }
        }

        Ok(ExecResult {
            counts,
            statevector: last_state,
            shots_executed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qsim_core::Qubit;
    use qsim_core::backend::RunOptions;
    use qsim_core::templates::BellPair;

    fn run_counts(circuit: &Circuit, shots: u64, seed: u64) -> Counts {
        let sim = StatevectorContract::default();
        let req = ExecRequest {
            circuit,
            options: RunOptions {
                shots,
                seed: Some(seed),
                include_statevector: false,
            },
        };
        sim.run(req).unwrap().counts
    }

    #[test]
    fn bell_statevector_has_two_equal_amplitudes() {
        let circuit = Circuit::builder(2)
            .apply(&BellPair {
                control: Qubit(0),
                target: Qubit(1),
            })
            .build()
            .unwrap();
        let sim = StatevectorContract::default();
        let sv = sim.new_statevec(&circuit).unwrap();
        let expected = std::f64::consts::FRAC_1_SQRT_2;
        assert!((sv[0].re - expected).abs() < 1e-12); // |00)
        assert!(sv[1].norm() < 1e-12); // |01)
        assert!(sv[2].norm() < 1e-12); // |10)
        assert!((sv[3].re - expected).abs() < 1e-12); // |11)
    }

    #[test]
    fn bell_counts_only_zero_zero_and_one_one() {
        let circuit = Circuit::builder(2)
            .apply(&BellPair {
                control: Qubit(0),
                target: Qubit(1),
            })
            .measure_all()
            .build()
            .unwrap();
        let counts = run_counts(&circuit, 2000, 42);
        assert_eq!(counts.total(), 2000);
        let keys: Vec<&str> = counts.0.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["00", "11"]);
        let c00 = counts.0["00"];
        assert!((800..=1200).contains(&c00), "c00 = {c00}");
    }

    #[test]
    fn x_gate_flips_to_one() {
        let circuit = Circuit::builder(1).x(0).measure_all().build().unwrap();
        let counts = run_counts(&circuit, 100, 1);
        assert_eq!(counts.0.get("1"), Some(&100));
    }

    #[test]
    fn hadamard_splits_fifty_fifty() {
        let circuit = Circuit::builder(1).h(0).measure_all().build().unwrap();
        let counts = run_counts(&circuit, 4000, 7);
        let c1 = counts.0["1"];
        assert!((1600..=2400).contains(&c1), "c1 = {c1}");
    }

    #[test]
    fn toffoli_flips_only_when_both_controls_set() {
        let mut circuit = Circuit::builder(3);
        circuit.x(0).x(1).ccx(0, 1, 2).measure_all();
        let circuit = circuit.build().unwrap();
        let counts = run_counts(&circuit, 50, 3);
        assert_eq!(counts.0.get("111"), Some(&50));
    }

    #[test]
    fn mid_circuit_measurement_collapses() {
        // caught H then 2 measure procedures. Expecting that match will happen
        let circuit = Circuit::builder_bits_exact(1, 2)
            .h(0)
            .measure(0, 0)
            .measure(0, 1)
            .build()
            .unwrap();
        let counts = run_counts(&circuit, 500, 11);
        for key in counts.0.keys() {
            assert!(key == "00" || key == "11", "key = {key}");
        }
    }

    #[test]
    fn reset_returns_to_zero() {
        let circuit = Circuit::builder(1)
            .x(0)
            .reset(0)
            .measure_all()
            .build()
            .unwrap();
        let counts = run_counts(&circuit, 50, 5);
        assert_eq!(counts.0.get("0"), Some(&50));
    }

    #[test]
    fn swap_exchanges_states() {
        let circuit = Circuit::builder(2)
            .x(0)
            .swap(0, 1)
            .measure_all()
            .build()
            .unwrap();
        let counts = run_counts(&circuit, 50, 9);
        assert_eq!(counts.0.get("10"), Some(&50));
    }

    #[test]
    fn max_qubit_limit_is_enforced() {
        let circuit = Circuit::builder(4).h(0).build().unwrap();
        let sim = StatevectorContract::new(3);
        let req = ExecRequest {
            circuit: &circuit,
            options: RunOptions::default(),
        };
        let err = sim.run(req).unwrap_err();
        assert!(matches!(err, BackendError::Limit { .. }));
    }

    #[test]
    fn statevector_mode_rejects_measurement() {
        let circuit = Circuit::builder(1).h(0).measure_all().build().unwrap();
        let sim = StatevectorContract::default();
        let err = sim.new_statevec(&circuit).unwrap_err();
        assert!(matches!(err, BackendError::Unsupported { .. }));
    }

    #[test]
    fn controlled_z_on_plus_plus_creates_phases() {
        // |+)|+) -> CZ
        // |11) gets a negative
        let circuit = Circuit::builder(2).h(0).h(1).cz(0, 1).build().unwrap();
        let sim = StatevectorContract::default();
        let sv = sim.new_statevec(&circuit).unwrap();
        assert!((sv[3].re + 0.5).abs() < 1e-12);
        assert!(sv[3].im.abs() < 1e-12);
    }
}
