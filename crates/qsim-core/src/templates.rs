//!
//! Embedded circuit templates for testing from a various sides
//! All circuits presented here are public for client side
//! and can use by users in the web
//!
use crate::circuit::Buildable;
use crate::circuit::CircuitBuilder;
use crate::qubit::Qubit;

/// Bell circuit on the states of H + CX.
#[derive(Clone, Copy, Debug)]
pub struct BellPair {
    pub control: Qubit,
    pub target: Qubit,
}

impl Buildable for BellPair {
    fn build(&self, b: &mut CircuitBuilder) {
        b.h(self.control.0).cx(self.control.0, self.target.0);
    }
}

///
/// H on the 1st qubit then CX chain
///
#[derive(Clone, Debug)]
pub struct Ghz {
    pub qubits: Vec<Qubit>,
}

impl Buildable for Ghz {
    fn build(&self, b: &mut CircuitBuilder) {
        let Some(first) = self.qubits.first() else {
            return;
        };
        b.h(first.0);
        for pair in self.qubits.windows(2) {
            b.cx(pair[0].0, pair[1].0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuit::Circuit;
    use crate::circuit::Instruction;
    use crate::gate::{GateSpec, StdGate};

    #[test]
    fn bell_pair_produces_h_then_cx() {
        let circuit = Circuit::builder(2)
            .apply(&BellPair {
                control: Qubit(0),
                target: Qubit(1),
            })
            .build()
            .unwrap();
        assert_eq!(circuit.len(), 2);
        assert!(matches!(
            &circuit.get_instructions()[0],
            Instruction::Gate {
                spec: GateSpec::Std(StdGate::H),
                ..
            }
        ));
        assert!(matches!(
            &circuit.get_instructions()[1],
            Instruction::Gate {
                spec: GateSpec::Controlled {
                    base: StdGate::X,
                    ..
                },
                ..
            }
        ));
    }

    #[test]
    fn ghz_on_three_qubits() {
        let qubits: Vec<Qubit> = (0..3).map(Qubit).collect();
        let circuit = Circuit::builder(3).apply(&Ghz { qubits }).build().unwrap();
        assert_eq!(circuit.len(), 3); // h + cx + cx
    }

    #[test]
    fn ghz_on_empty_list_is_noop() {
        let circuit = Circuit::builder(1)
            .apply(&Ghz { qubits: vec![] })
            .build()
            .unwrap();
        assert!(circuit.is_empty());
    }
}
