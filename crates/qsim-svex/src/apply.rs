//!
//! Application of instructions to current state vector.
//! Definiting bit k is low significant bit
//!
use num_complex::Complex64;
use qsim_core::Control;
use qsim_core::circuit::Instruction;
use qsim_core::gate::ControlState;
use qsim_core::gate::GateSpec;
use qsim_core::gate::StdGate;
use rand::Rng;
use rand::rngs::StdRng;

use crate::matrices::matrix_of;

///
/// Initial setting for state vector (meant that it will be zeroed)
/// First complex in the vector := (1, 0i)
///
pub(crate) fn new_state(num_qubits: u32) -> Vec<Complex64> {
    let mut state = vec![Complex64::new(0.0, 0.0); 1usize << num_qubits];
    state[0] = Complex64::new(1.0, 0.0);
    state
}

///
/// Transform bitvector into UTF string
///
pub(crate) fn vec_to_string(bits: &[bool]) -> String {
    bits.iter()
        .rev()
        .map(|&b| if b { '1' } else { '0' })
        .collect()
}

///
/// Apply single instruction of the given circuit -> update bits
///
pub(crate) fn apply_operation(
    state: &mut [Complex64],
    num_qubits: u32,
    op: &Instruction,
    rng: &mut StdRng,
    bits: &mut [bool],
) -> Result<(), String> {
    match op {
        Instruction::Gate { spec, qubits } => {
            let targets: Vec<u32> = qubits.iter().map(|q| q.0).collect();
            let (base, controls) = match spec {
                GateSpec::Std(g) => (g, &[][..]),
                GateSpec::Controlled { base, controls } => (base, controls.as_slice()),
            };
            let matrix = matrix_of(base);
            apply_unitary(state, num_qubits, &targets, controls, &matrix);
            Ok(())
        }
        Instruction::Measure { qubit, bit: clbit } => {
            let bit = measure_and_collapse(state, qubit.0, rng);
            let idx = clbit.0 as usize;
            if idx >= bits.len() {
                return Err(format!("Классический бит {idx} вне регистра"));
            }
            bits[idx] = bit;
            Ok(())
        }
        Instruction::Reset(qubit) => {
            let bit = measure_and_collapse(state, qubit.0, rng);
            if bit {
                apply_unitary(state, num_qubits, &[qubit.0], &[], &matrix_of(&StdGate::X));
            }
            Ok(())
        }
        Instruction::Barrier(_) => Ok(()),
    }
}
///
/// Application of unitmatrix to the targets/ctargets
///
/// Iterates over basic indeces where target bits are equal zero &
/// controlled bits are match with required state.
///
/// For each state the amplitude silce collects, then multiplies by
/// matrix.
///
fn apply_unitary(
    state: &mut [Complex64],
    num_qubits: u32,
    targets: &[u32],
    controls: &[Control],
    matrix: &[Complex64],
) {
    let n = num_qubits as usize;
    let k = targets.len();
    let dim = 1usize << k;
    if dim <= 1 {
        return;
    }

    let target_mask: usize = targets
        .iter() // <-- iterate over zeroes
        .fold(0, |m, &q| m | (1_usize << q));

    // ActiveHigh = 1 / ActiveLow = 0
    let (ctrl_mask, ctrl_pattern) = controls.iter().fold((0_usize, 0_usize), |(mask, pat), c| {
        let bit = 1_usize << c.qubit.0;
        match c.state {
            ControlState::ActiveHigh => (mask | bit, pat | bit),
            ControlState::ActiveLow => (mask | bit, pat),
        }
    });

    // Index the slice item by target positions
    let mut slice = vec![Complex64::new(0.0, 0.0); dim];
    for base in 0..(1_usize << n) {
        if base & target_mask != 0 {
            continue;
        }
        if base & ctrl_mask != ctrl_pattern {
            continue;
        }

        for (j, amp) in slice.iter_mut().enumerate() {
            *amp = state[compose(base, targets, j)];
        }
        // mulitply by matrix
        for j in 0..dim {
            let mut acc = Complex64::new(0.0, 0.0);
            for (l, m) in matrix[j * dim..(j + 1) * dim].iter().enumerate() {
                acc += *m * slice[l];
            }
            state[compose(base, targets, j)] = acc;
        }
    }
}

///
/// Composes base bits and bits of target positioned by j
///
fn compose(base: usize, targets: &[u32], j: usize) -> usize {
    let mut idx = base;
    for (t, &q) in targets.iter().enumerate() {
        if j & (1_usize << t) != 0 {
            idx |= 1_usize << q;
        }
    }
    idx
}

///
/// Measure of one qubit then collapse to return the observing bit
///
fn measure_and_collapse(state: &mut [Complex64], qubit: u32, rng: &mut StdRng) -> bool {
    let bit = 1usize << qubit;
    let p1: f64 = state
        .iter()
        .enumerate()
        .filter(|(i, _)| i & bit != 0)
        .map(|(_, a)| a.norm_sqr())
        .sum();

    let outcome = if p1 <= f64::EPSILON {
        false
    } else if p1 >= 1.0 - f64::EPSILON {
        true
    } else {
        rng.random::<f64>() < p1
    };

    // Обнулить несовпавшую ветвь и перенормировать.
    let keep_p = if outcome { p1 } else { 1.0 - p1 };
    let norm = if keep_p > f64::EPSILON {
        1.0 / keep_p.sqrt()
    } else {
        0.0
    };
    for (i, amp) in state.iter_mut().enumerate() {
        let matches = (i & bit != 0) == outcome;
        if !matches {
            *amp = Complex64::new(0.0, 0.0);
        } else {
            *amp *= norm;
        }
    }
    outcome
}
