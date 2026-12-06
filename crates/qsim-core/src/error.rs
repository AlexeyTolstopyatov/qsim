//!
//! This module presents a core errors
//!
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum CoreError {
    #[error("Qubit {qubit} is out of bounds [0, {num_qubits})")]
    QubitOutOfRange { qubit: u32, num_qubits: u32 },

    #[error("Bit {bit} is out of bounds [0, {bit_count})")]
    BitOutOfRange { bit: u32, bit_count: u32 },

    #[error("Gate [{gate}] waits for {expected} shots, but given {actual} qubit")]
    ArityMismatch {
        gate: String,
        expected: usize,
        actual: usize,
    },
    #[error("Qubit {qubit} was set up twice per instruction")]
    DuplicateOperand { qubit: u32 },

    #[error("Empty control qubit set. Use non-controlled gate intead of [{gate}]")]
    EmptyControlSet { gate: String },

    #[error("Was {actual} parameters but [{gate}] expects {expected}")]
    ParamCountMismatch {
        gate: String,
        expected: usize,
        actual: usize,
    },
    #[error(
        "Invalid character [{ch}] in the [{label}] Pauli label. (Expecting I, X, Y, Z)"
    )]
    InvalidPauliLabel { label: String, ch: char },
}
