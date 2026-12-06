use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use num_complex::Complex64;
use roqoqo::backends::EvaluatingBackend;
use roqoqo::operations::*;
use roqoqo::Circuit;
use roqoqo_quest::Backend;

use qsim_core::{
    BackendError, Caps, Control, ControlState, Counts, ExecContract, ExecRequest, ExecResult,
    GateSpec, Instruction, Qubit, RunOptions, StdGate,
};

pub struct RoqoqoContract;

const BIT_REG: &str = "ro";
const STATE_REG: &str = "state";

fn q2u(q: Qubit) -> usize {
    q.0 as usize
}

fn std_gate_to_ops(gate: &StdGate, qubits: &[Qubit]) -> Vec<Operation> {
    let q = q2u(qubits[0]);
    match gate {
        StdGate::Id => vec![Identity::new(q).into()],
        StdGate::H => vec![Hadamard::new(q).into()],
        StdGate::X => vec![PauliX::new(q).into()],
        StdGate::Y => vec![PauliY::new(q).into()],
        StdGate::Z => vec![PauliZ::new(q).into()],

        StdGate::S => vec![SGate::new(q).into()],
        StdGate::Sdg => vec![RotateZ::new(q, (-FRAC_PI_2).into()).into()],
        StdGate::T => vec![TGate::new(q).into()],
        StdGate::Tdg => vec![RotateZ::new(q, (-FRAC_PI_4).into()).into()],

        StdGate::Sx => vec![RotateX::new(q, FRAC_PI_2.into()).into()],

        StdGate::Rx(t) => vec![RotateX::new(q, (*t).into()).into()],
        StdGate::Ry(t) => vec![RotateY::new(q, (*t).into()).into()],
        StdGate::Rz(t) => vec![RotateZ::new(q, (*t).into()).into()],
        StdGate::P(p) => vec![PhaseShift::new(q, (*p).into()).into()],

        // U3(t,f,l) = Rz(t) Ry(f) Rz(l)
        StdGate::U3 { theta, phi, lam } => vec![
            RotateZ::new(q, (*lam).into()).into(),
            RotateY::new(q, (*theta).into()).into(),
            RotateZ::new(q, (*phi).into()).into(),
        ],

        StdGate::Swap => vec![SWAP::new(q2u(qubits[0]), q2u(qubits[1])).into()],
    }
}

fn controlled_to_ops(
    base: &StdGate,
    targets: &[Qubit],
    controls: &[Control],
) -> Result<Vec<Operation>, BackendError> {
    if controls.len() != 1 {
        return Err(BackendError::Internal(
            "Roqoqo: Only single controlled qubit is supported!".to_string(),
        ));
    }
    let ctrl = &controls[0];
    let cq = q2u(ctrl.qubit);
    let tq = q2u(targets[0]);

    let flip = ctrl.state == ControlState::ActiveLow;

    let core: Vec<Operation> = match base {
        StdGate::X => vec![CNOT::new(cq, tq).into()],
        StdGate::Y => vec![ControlledPauliY::new(cq, tq).into()],
        StdGate::Z => vec![ControlledPauliZ::new(cq, tq).into()],

        StdGate::S => vec![ControlledPhaseShift::new(cq, tq, FRAC_PI_2.into()).into()],
        StdGate::Sdg => vec![ControlledPhaseShift::new(cq, tq, (-FRAC_PI_2).into()).into()],
        StdGate::T => vec![ControlledPhaseShift::new(cq, tq, FRAC_PI_4.into()).into()],
        StdGate::Tdg => vec![ControlledPhaseShift::new(cq, tq, (-FRAC_PI_4).into()).into()],
        StdGate::P(p) => vec![ControlledPhaseShift::new(cq, tq, (*p).into()).into()],

        StdGate::Sx => vec![ControlledRotateX::new(cq, tq, FRAC_PI_2.into()).into()],
        StdGate::Rx(t) => vec![ControlledRotateX::new(cq, tq, (*t).into()).into()],
        
        StdGate::Swap => vec![
            ControlledSWAP::new(cq, q2u(targets[0]), q2u(targets[1])).into()
        ],

        StdGate::Id => vec![],

        // explicit 
        _ => {
            return Err(BackendError::Internal(format!(
                "controlled {} not supported",
                base.name()
            )));
        }
    };

    let mut result = Vec::with_capacity(core.len() + 2);
    if flip {
        result.push(PauliX::new(cq).into());
    }
    result.extend(core);
    if flip {
        result.push(PauliX::new(cq).into());
    }
    Ok(result)
}

fn instruction_to_ops(instr: &Instruction) -> Result<Vec<Operation>, BackendError> {
    match instr {
        Instruction::Gate { spec, qubits } => match spec {
            GateSpec::Std(g) => Ok(std_gate_to_ops(g, qubits)),
            GateSpec::Controlled { base, controls } => {
                controlled_to_ops(base, qubits, controls)
            }
        },
        Instruction::Measure { qubit, bit } => {
            // BIT_REG must be defined in the [::build_circuit]
            Ok(vec![MeasureQubit::new(
                q2u(*qubit),
                BIT_REG.to_string(),
                bit.0 as usize,
            )
                .into()])
        }
        Instruction::Reset(q) => Ok(vec![PragmaActiveReset::new(q2u(*q)).into()]),
        Instruction::Barrier(_) => Ok(vec![]),
    }
}

fn build_circuit(
    instructions: &[Instruction],
    num_qubits: usize,
    bit_count: usize,
    shots: u64,
    include_statevector: bool,
) -> Result<Circuit, BackendError> {
    let mut circuit = Circuit::new();

    let has_measure = instructions
        .iter()
        .any(|i| matches!(i, Instruction::Measure { .. }));
    if has_measure || shots > 0 {
        circuit.add_operation(DefinitionBit::new(
            BIT_REG.to_string(),
            bit_count,
            true,
        ));
    }

    for instr in instructions {
        for op in instruction_to_ops(instr)? {
            circuit.add_operation(op);
        }
    }

    // Захват statevector
    if include_statevector {
        let dim = 1usize << num_qubits;
        circuit.add_operation(DefinitionComplex::new(
            STATE_REG.to_string(),
            dim,
            true,
        ));
        circuit.add_operation(PragmaGetStateVector::new(
            STATE_REG.to_string(),
            None, // current state/not null
        ));
    }
    
    if shots > 0 {
        circuit.add_operation(PragmaSetNumberOfMeasurements::new(
            shots as usize,
            BIT_REG.to_string(),
        ));
    }

    Ok(circuit)
}

impl RoqoqoContract {
    fn execute(
        &self,
        instructions: &[Instruction],
        num_qubits: usize,
        bit_count: usize,
        options: &RunOptions,
    ) -> Result<ExecResult, BackendError> {
        let shots = options.shots;
        let circuit = build_circuit(
            instructions,
            num_qubits,
            bit_count,
            shots,
            options.include_statevector,
        )?;

        let mut backend = Backend::new(num_qubits, None);

        let (bit_regs, _float_regs, complex_regs) = backend
            .run_circuit(&circuit)
            .map_err(|e| BackendError::Internal(format!("roqoqo-quest: {e:?}")))?;

        let mut counts = BTreeMap::<String, u64>::new();
        if let Some(shots_vec) = bit_regs.get(BIT_REG) {
            for shot in shots_vec {
                let key: String = shot
                    .iter()
                    .rev()
                    .map(|b| if *b { '1' } else { '0' })
                    .collect();
                *counts.entry(key).or_insert(0) += 1;
            }
        }

        let statevector = if options.include_statevector {
            complex_regs
                .get(STATE_REG)
                .and_then(|vecs| vecs.last()) // последний прогон
                .map(|sv| sv.iter().map(|c| Complex64::new(c.re, c.im)).collect())
        } else {
            None
        };

        let shots_executed = if shots > 0 { shots } else { 1 };

        Ok(ExecResult {
            counts: Counts(counts),
            statevector,
            shots_executed,
        })
    }
}

impl ExecContract for RoqoqoContract {
    fn name(&self) -> &'static str {
        "Roqoqo"
    }

    fn caps(&self) -> Caps {
        Caps {
            name: self.name(),
            max_qubits: 24,
            supports_reset: true,
            supports_mid_circuit_measure: false,
        }
    }

    fn run(&self, request: ExecRequest<'_>) -> Result<ExecResult, BackendError> {
        let circuit = request.circuit;
        let options = &request.options;
        let caps = self.caps();

        if circuit.get_qubit_count() > caps.max_qubits {
            return Err(BackendError::Limit {
                backend: self.name(),
                reason: format!(
                    "Limit {} qubits! Given {} qubits is more than expected.",
                    caps.max_qubits,
                    circuit.get_qubit_count(),
                ),
            });
        }

        let instructions = circuit.get_instructions();
        let num_qubits = circuit.get_qubit_count() as usize;
        let bit_count = circuit.get_bit_count() as usize;

        self.execute(instructions, num_qubits, bit_count, options)
    }
}

impl Default for RoqoqoContract {
    fn default() -> Self {
        RoqoqoContract {}
    }
}