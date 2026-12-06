//!
//! This module describes a [Circuit] the intermediate reinterpretation
//! of structural or binary file into registered instruction chain to send it next
//! to requesting backend in the [ExecRequest]
//!
//! The modification of [Circuit] is happening in the [CircuitBuilder]
//!
//! All circuit-like objects must be [Buildable]. This trait uses to provide
//! build method which returns a [CircuitBuilder] instance for next composes
//!
use crate::error::CoreError;
use crate::gate::Control;
use crate::gate::GateSpec;
use crate::gate::StdGate;
use crate::qubit::Bit;
use crate::qubit::Qubit;

///
/// Instruction from the [Circuit] instruction chain
/// Expecting one from four possible variants
///  - [StdGate(spec, qvec)] the "Standard Gate" with a specific and qubit vector
///  - [Measure(q, b)] the measurement instruction which tells immediately init/update counters
///  - [Reset(q)] the command to rewrite anything in the [q] to zero
///  - [Barrier(qvec)]
///
#[derive(Clone, Debug, PartialEq)]
pub enum Instruction {
    /// Standard gate describes a type with two members in:
    ///  - [GateSpec] - What needs to apply?
    ///  - [Vec<Qubit>] - To what it needs to be applied?
    ///
    /// Controlled [Qubit]s are locates in the [GateSpec::Controlled] union member
    Gate { spec: GateSpec, qubits: Vec<Qubit> },
    /// Measure qubit into bit
    Measure { qubit: Qubit, bit: Bit },
    /// Zero the qubit
    Reset(Qubit),
    Barrier(Vec<Qubit>),
}

///
/// Quantum circuit definition
///
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    qubit_count: u32,
    bit_count: u32,
    instructions: Vec<Instruction>,
}

impl Circuit {
    /// Return a builder instance
    /// bits count are equal requested qubit count
    pub fn builder(num_qubits: u32) -> CircuitBuilder {
        CircuitBuilder::new(num_qubits)
    }

    /// Return a builder instance with explicit bit count
    pub fn builder_bits_exact(num_qubits: u32, num_clbits: u32) -> CircuitBuilder {
        CircuitBuilder::bits_exact(num_qubits, num_clbits)
    }

    pub fn get_qubit_count(&self) -> u32 {
        self.qubit_count
    }

    pub fn get_bit_count(&self) -> u32 {
        self.bit_count
    }

    pub fn get_instructions(&self) -> &[Instruction] {
        &self.instructions
    }

    pub fn len(&self) -> usize {
        self.instructions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.instructions.is_empty()
    }
}

///
/// Circuit Builder
///
#[derive(Debug)]
pub struct CircuitBuilder {
    qubit_count: u32,
    bit_count: u32,
    instructions: Vec<Instruction>,
    error: Option<CoreError>,
}

impl CircuitBuilder {
    /// Parametric constructor with equal count of bit/qubit
    pub fn new(qubit_cnt: u32) -> Self {
        Self::bits_exact(qubit_cnt, qubit_cnt)
    }

    /// Parametric constructor with explicitly set bit/qubit count
    pub fn bits_exact(num_qubits: u32, num_clbits: u32) -> Self {
        CircuitBuilder {
            qubit_count: num_qubits,
            bit_count: num_clbits,
            instructions: Vec::new(),
            error: None,
        }
    }

    /// Remember first fail in the chain. Next errors will be ignored
    fn fail(&mut self, err: CoreError) -> &mut Self {
        if self.error.is_none() {
            self.error = Some(err);
        }
        self
    }

    fn check_qubit(&self, q: u32) -> bool {
        q < self.qubit_count
    }

    fn check_bit(&self, c: u32) -> bool {
        c < self.bit_count
    }

    /// Gate check
    /// Returns a first validation fail
    pub fn try_push_gate(&mut self, spec: GateSpec, qubits: Vec<u32>) -> Result<(), CoreError> {
        for &q in &qubits {
            if q >= self.qubit_count {
                return Err(CoreError::QubitOutOfRange {
                    qubit: q,
                    num_qubits: self.qubit_count,
                });
            }
        }
        let expected = spec.get_target_count();
        if qubits.len() != expected {
            return Err(CoreError::ArityMismatch {
                gate: spec.get_name(),
                expected,
                actual: qubits.len(),
            });
        }
        let controls: Vec<Control> = match &spec {
            GateSpec::Std(_) => Vec::new(),
            GateSpec::Controlled { controls, .. } => {
                if controls.is_empty() {
                    return Err(CoreError::EmptyControlSet { gate: spec.get_name() });
                }
                controls.clone()
            }
        };
        for c in &controls {
            if c.qubit.0 >= self.qubit_count {
                return Err(CoreError::QubitOutOfRange {
                    qubit: c.qubit.0,
                    num_qubits: self.qubit_count,
                });
            }
        }

        let mut seen: Vec<u32> = qubits.clone();
        for c in &controls {
            if seen.contains(&c.qubit.0) {
                return Err(CoreError::DuplicateOperand { qubit: c.qubit.0 });
            }
            seen.push(c.qubit.0);
        }
        let targets = qubits.into_iter().map(Qubit).collect();
        self.instructions.push(Instruction::Gate {
            spec,
            qubits: targets,
        });

        Ok(())
    }

    fn std(&mut self, gate: StdGate, qubits: &[u32]) -> &mut Self {
        if let Err(e) = self.try_push_gate(GateSpec::Std(gate), qubits.to_vec()) {
            self.fail(e);
        }
        self
    }

    pub fn id(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::Id, &[q])
    }
    pub fn h(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::H, &[q])
    }
    pub fn x(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::X, &[q])
    }
    pub fn y(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::Y, &[q])
    }
    pub fn z(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::Z, &[q])
    }
    pub fn s(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::S, &[q])
    }
    pub fn sdg(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::Sdg, &[q])
    }
    pub fn t(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::T, &[q])
    }
    pub fn tdg(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::Tdg, &[q])
    }
    pub fn sx(&mut self, q: u32) -> &mut Self {
        self.std(StdGate::Sx, &[q])
    }
    pub fn rx(&mut self, theta: f64, q: u32) -> &mut Self {
        self.std(StdGate::Rx(theta), &[q])
    }
    pub fn ry(&mut self, theta: f64, q: u32) -> &mut Self {
        self.std(StdGate::Ry(theta), &[q])
    }
    pub fn rz(&mut self, theta: f64, q: u32) -> &mut Self {
        self.std(StdGate::Rz(theta), &[q])
    }
    pub fn p(&mut self, lam: f64, q: u32) -> &mut Self {
        self.std(StdGate::P(lam), &[q])
    }
    pub fn u3(&mut self, theta: f64, phi: f64, lam: f64, q: u32) -> &mut Self {
        self.std(StdGate::U3 { theta, phi, lam }, &[q])
    }
    pub fn swap(&mut self, a: u32, b: u32) -> &mut Self {
        self.std(StdGate::Swap, &[a, b])
    }
    pub fn controlled(&mut self, base: StdGate, controls: &[u32], targets: &[u32]) -> &mut Self {
        let ctrls: Vec<Control> = controls.iter().map(|&q| Control::high(Qubit(q))).collect();
        let spec = GateSpec::Controlled {
            base,
            controls: ctrls,
        };
        if let Err(e) = self.try_push_gate(spec, targets.to_vec()) {
            self.fail(e);
        }
        self
    }

    /// CNOT / CX
    pub fn cx(&mut self, control: u32, target: u32) -> &mut Self {
        self.controlled(StdGate::X, &[control], &[target])
    }
    /// CY
    pub fn cy(&mut self, control: u32, target: u32) -> &mut Self {
        self.controlled(StdGate::Y, &[control], &[target])
    }
    /// CZ
    pub fn cz(&mut self, control: u32, target: u32) -> &mut Self {
        self.controlled(StdGate::Z, &[control], &[target])
    }
    /// CH
    pub fn ch(&mut self, control: u32, target: u32) -> &mut Self {
        self.controlled(StdGate::H, &[control], &[target])
    }
    ///
    /// Toffoli
    ///
    pub fn ccx(&mut self, c0: u32, c1: u32, target: u32) -> &mut Self {
        self.controlled(StdGate::X, &[c0, c1], &[target])
    }
    pub fn mcx(&mut self, controls: &[u32], target: u32) -> &mut Self {
        self.controlled(StdGate::X, controls, &[target])
    }

    ///
    /// Measure qubit to bit
    ///
    pub fn measure(&mut self, qubit: u32, bit: u32) -> &mut Self {
        if !self.check_qubit(qubit) {
            return self.fail(CoreError::QubitOutOfRange {
                qubit,
                num_qubits: self.qubit_count,
            });
        }
        if !self.check_bit(bit) {
            return self.fail(CoreError::BitOutOfRange {
                bit,
                bit_count: self.bit_count,
            });
        }
        self.instructions.push(Instruction::Measure {
            qubit: Qubit(qubit),
            bit: Bit(bit),
        });
        self
    }

    pub fn measure_all(&mut self) -> &mut Self {
        let n = self.qubit_count;
        for q in 0..n {
            self.measure(q, q);
        }
        self
    }

    pub fn reset(&mut self, q: u32) -> &mut Self {
        if self.check_qubit(q) {
            self.instructions.push(Instruction::Reset(Qubit(q)));
        } else {
            self.fail(CoreError::QubitOutOfRange {
                qubit: q,
                num_qubits: self.qubit_count,
            });
        }
        self
    }

    pub fn barrier(&mut self, qubits: &[u32]) -> &mut Self {
        let mut ok = true;
        for &q in qubits {
            if q >= self.qubit_count {
                self.fail(CoreError::QubitOutOfRange {
                    qubit: q,
                    num_qubits: self.qubit_count,
                });
                ok = false;
            }
        }
        if ok {
            self.instructions.push(Instruction::Barrier(
                qubits
                    .iter()
                    .map(|&q| Qubit(q))
                    .collect(),
            ));
        }
        self
    }

    ///
    /// Embed circuit component
    ///
    pub fn apply<TCircuit: Buildable + ?Sized>(&mut self, template: &TCircuit) -> &mut Self {
        template.build(self);
        self
    }

    ///
    /// Finish the building or return a first building error
    ///
    pub fn build(&mut self) -> Result<Circuit, CoreError> {
        match self.error.take() {
            Some(err) => Err(err),
            None => Ok(Circuit {
                qubit_count: self.qubit_count,
                bit_count: self.bit_count,
                instructions: std::mem::take(&mut self.instructions),
            }),
        }
    }
}

///
/// Little trait for all circuit-like types
/// The quantum circuit must have possibility to build. That's why all circuit types
/// are traits like Buildable (i.e. "ready to build").
///
/// By other words it sounds like:
/// "All circuit components are embeds into circuit by [CircuitBuilder::apply]"
///
pub trait Buildable {
    /// Написать фрагмент схемы, используя предоставленный сборщик
    fn build(&self, builder: &mut CircuitBuilder);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bell_builder_produces_expected_instructions() {
        // In OOP languages (mostly C#) this function call chain called Fluent API
        // but here it called "builder pattern?"
        let circuit = Circuit::builder(2)
            .h(0)
            .cx(0, 1)
            .measure_all()
            .build()
            .unwrap();
        assert_eq!(circuit.get_qubit_count(), 2);
        assert_eq!(circuit.get_bit_count(), 2);
        assert_eq!(circuit.len(), 4);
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
    fn out_of_range_qubit_is_reported_at_build() {
        let err = Circuit::builder(2).h(0).cx(0, 5).build().unwrap_err();
        assert!(matches!(
            err,
            CoreError::QubitOutOfRange {
                qubit: 5,
                num_qubits: 2
            }
        ));
    }

    #[test]
    fn duplicate_operand_is_rejected() {
        let err = Circuit::builder(2).cx(0, 0).build().unwrap_err();
        assert!(matches!(err, CoreError::DuplicateOperand { qubit: 0 }));
    }

    #[test]
    fn arity_mismatch_is_rejected() {
        let err = Circuit::builder(3)
            .try_push_gate(GateSpec::Std(StdGate::Swap), vec![0])
            .map(|_| ())
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::ArityMismatch {
                expected: 2,
                actual: 1,
                ..
            }
        ));
    }

    #[test]
    fn measure_out_of_clbit_range_is_rejected() {
        let err = Circuit::builder_bits_exact(2, 1)
            .measure(0, 1)
            .build()
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::BitOutOfRange {
                bit: 1,
                bit_count: 1
            }
        ));
    }
}
