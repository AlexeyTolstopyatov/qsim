//! 
//! Implementation of [try_expect] method for state vectors engine
//! Wanting to get values of observables (phi|0|phi)
//! 
//! Firstly the circuit is going to clean vector with no any changes
//! then for each Pauli term the "weight?" is counting
//! 
//! the Pauli operator in the basis is moving indexes -> multiplies Mat(...) by phase
//! value. 
//! That's why isn't necessary to build Mat(2^n; 2^n). This is a huge operation, right? 
//!
use num_complex::Complex64;
use qsim_core::backend::BackendError;
use qsim_core::circuit::Circuit;
use qsim_core::operator::Pauli;
use qsim_core::operator::Observable;
use qsim_core::operator::PauliTerm;

use crate::statevec::StatevectorContract;

impl StatevectorContract {
    ///
    /// Expecting obervable value for non-observable circuit
    ///
    /// The circuit is evolving into clean state |phi) then returns back
    /// Resets and Barriers are not accepts because of them can change the circuit state
    /// 
    pub fn try_expect(
        &self,
        circuit: &Circuit,
        observable: &Observable,
    ) -> Result<f64, BackendError> {
        if observable
            .num_qubits()
            .is_some_and(|need| need > circuit.get_qubit_count())
        {
            return Err(BackendError::Invalid(
                qsim_core::error::CoreError::QubitOutOfRange {
                    qubit: observable.num_qubits().unwrap() - 1,
                    num_qubits: circuit.get_qubit_count(),
                },
            ));
        }
        let state = self.new_statevec(circuit)?;
        let mut acc = 0.0;
        for term in observable.get_terms() {
            acc += term.coefficient * expectation_term(&state, term);
        }
        Ok(acc)
    }
}

///
/// (phi|P|phi) for single Pauli
///
/// ```text
/// Re(dot(conj(phi), P|phi)))
/// ```
fn expectation_term(state: &[Complex64], term: &PauliTerm) -> f64 {
    // Маска переворачиваемых битов (X и Y меняют базисное состояние).
    let mut flip_mask: usize = 0;
    for (q, pauli) in &term.ops {
        if matches!(pauli, Pauli::X | Pauli::Y) {
            flip_mask |= 1usize << q.0;
        }
    }
    // Build of P|phi) and scalar product
    let mut result = 0.0;
    for (i, amp) in state.iter().enumerate() {
        let target = i ^ flip_mask;
        let mut term_phase = Complex64::new(1.0, 0.0);
        for (q, pauli) in &term.ops {
            let bit_set = (i >> q.0) & 1 == 1;
            match pauli {
                Pauli::I | Pauli::X => {}
                Pauli::Z => {
                    if bit_set {
                        term_phase = -term_phase;
                    }
                }
                Pauli::Y => {
                    // Y|0) = i|1) -> Y|1) = -i|0⟩.
                    // Needs to take a sign by source...
                    // This fork is faster than multiplication by 64bit complex
                    term_phase *= if bit_set {
                        Complex64::new(0.0, -1.0)
                    } else {
                        Complex64::new(0.0, 1.0)
                    };
                }
            }
        }
        result += (amp.conj() * state[target] * term_phase).re;
    }
    result
}

#[cfg(test)]
mod tests {
    use qsim_core::Circuit;
    use qsim_core::operator::Observable;
    use qsim_core::operator::PauliTerm;
    use qsim_core::qubit::Qubit;

    use super::super::StatevectorContract;

    fn sim() -> StatevectorContract {
        StatevectorContract::default()
    }

    #[test]
    fn z_on_zero_is_one() {
        let circuit = Circuit::builder(1).build().unwrap(); // |0)
        let obs = Observable::from_label("Z").unwrap();
        assert!((sim().try_expect(&circuit, &obs).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn z_on_one_is_minus_one() {
        let circuit = Circuit::builder(1).x(0).build().unwrap(); // |1)
        let obs = Observable::from_label("Z").unwrap();
        assert!((sim().try_expect(&circuit, &obs).unwrap() + 1.0).abs() < 1e-12);
    }

    #[test]
    fn x_on_plus_is_one() {
        let circuit = Circuit::builder(1).h(0).build().unwrap(); // |+)
        let obs = Observable::from_label("X").unwrap();
        assert!((sim().try_expect(&circuit, &obs).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn x_on_zero_is_zero() {
        let circuit = Circuit::builder(1).build().unwrap();
        let obs = Observable::from_label("X").unwrap();
        assert!(sim().try_expect(&circuit, &obs).unwrap().abs() < 1e-12);
    }

    #[test]
    fn zz_on_bell_is_plus_one() {
        // (|00⟩+|11⟩)/sqrt(2) -> ⟨ZZ⟩ = +1.
        let circuit = Circuit::builder(2).h(0).cx(0, 1).build().unwrap();
        let obs = Observable::from_label("ZZ").unwrap();
        assert!((sim().try_expect(&circuit, &obs).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn yy_on_bell_is_minus_one() {
        let circuit = Circuit::builder(2).h(0).cx(0, 1).build().unwrap();
        let obs = Observable::from_label("YY").unwrap();
        assert!((sim().try_expect(&circuit, &obs).unwrap() + 1.0).abs() < 1e-12);
    }

    #[test]
    fn xx_on_bell_is_plus_one() {
        let circuit = Circuit::builder(2).h(0).cx(0, 1).build().unwrap();
        let obs = Observable::from_label("XX").unwrap();
        assert!((sim().try_expect(&circuit, &obs).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn y_on_plus_minus_is_minus_one() {
        let circuit = Circuit::builder(1).h(0).build().unwrap(); // |+)
        let obs = Observable::from_label("Y").unwrap();
        assert!(sim().try_expect(&circuit, &obs).unwrap().abs() < 1e-12);
    }

    #[test]
    fn sum_of_terms_scales() {
        let circuit = Circuit::builder(1).build().unwrap(); // |0)

        // 0.5*I + 0.5*Z, и (0|...|0) = 0.5 + 0.5 = 1
        let mut obs = qsim_core::operator::Observable::new();
        obs.push_term(PauliTerm::identity(0.5));

        let mut z = PauliTerm::z(Qubit(0));
        z.coefficient = 0.5;
        obs.push_term(z);

        assert!((sim().try_expect(&circuit, &obs).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn observable_wider_than_circuit_is_rejected() {
        let circuit = Circuit::builder(1).build().unwrap();
        let obs = Observable::from_label("ZZ").unwrap(); // требует 2 кубита
        let err = sim().try_expect(&circuit, &obs).unwrap_err();

        assert!(matches!(err, qsim_core::BackendError::Invalid(_)));
    }

    #[test]
    fn measurement_circuit_is_rejected() {
        let circuit = Circuit::builder(1).h(0).measure_all().build().unwrap();
        let obs = Observable::from_label("Z").unwrap();
        let err = sim().try_expect(&circuit, &obs).unwrap_err();
        assert!(matches!(err, qsim_core::BackendError::Unsupported { .. }));
    }
}