//!
//! This module presents interfaces for each backend/simulating engine
//! to communicate with server.
//! Core submodules mustn't know anything about next backend logic
//! 
use std::collections::BTreeMap;

use num_complex::Complex64;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;

use crate::circuit::Circuit;
use crate::error::CoreError;
use crate::Instruction;

///
/// Measurements Counter uses Qiskit vector notation
/// right bit means matches count 
///
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Counts(pub BTreeMap<String, u64>);

impl Counts {
    pub fn total(&self) -> u64 {
        self.0.values().sum()
    }
}

/// 
/// Curcuit run options for run_once methods
///
#[derive(Clone, Debug, PartialEq)]
pub struct RunOptions {
    /// Zero shots is an evolution of the state
    pub shots: u64,
    /// Random integers generator seed fixup
    pub seed: Option<u64>,
    /// Return a state of last curcuit run with filled counters
    /// (might use for a qsphere-like operations later)
    pub include_statevector: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            shots: 1024,
            seed: None,
            include_statevector: false,
        }
    }
}

///
/// Execution request tells that what needs to run (with some specifics)
/// to construct the diagram later
///
#[derive(Clone, Debug)]
pub struct ExecRequest<'a> {
    pub circuit: &'a Circuit,
    pub options: RunOptions,
}

///
/// Execution result tells the histogram details
/// which are send to the server->client serialization routine then 
/// to render it in UI
///
#[derive(Clone, Debug, Default)]
pub struct ExecResult {
    /// If [Circuit] contains no measurement instructions (see [Instruction::Measure])
    /// then counters treemap is staying empty
    pub counts: Counts,
    /// Last circuit execution state vector
    pub statevector: Option<Vec<Complex64>>,
    /// How many shots was really executed
    pub shots_executed: u64,
}

/// 
/// Features and configuration for each including backend
/// Requirements must be public to present it for clients
/// 
#[derive(Clone, Copy, Debug)]
pub struct Caps {
    /// Public shorten name of including backend which client can remember
    /// and look in the net for a sometime
    pub name: &'static str,
    /// Maximum qubit count limit 
    //  32-bit integer is too much already I suppose
    pub max_qubits: u32,
    /// Does the backend have a support of measurement operations
    /// at the circuit runtime.
    /// 
    /// Some circuits might contain [Instruction::Measure] instructions
    /// at the mid of instruction chain. If backend not supports them -> 
    /// this flag might be reset
    pub supports_mid_circuit_measure: bool,
    /// Does the backend supports a barrier [Instruction::Barrier] and reset [Instruction::Reset(q)] 
    /// instructions in the chain or not. If it supports this flag should be set
    pub supports_reset: bool,
}

#[derive(Debug, Error)]
pub enum BackendError {
    #[error(transparent)]
    Invalid(#[from] CoreError),

    #[error("Backend limits are `{backend}` qubits but {reason} given >:(")]
    Limit {
        backend: &'static str,
        reason: String,
    },

    #[error("The `{backend}` binding is not support the {feature} yet :(")]
    Unsupported {
        backend: &'static str,
        feature: &'static str,
    },

    #[error("Backend error: {0}")]
    Internal(String),
}

///
/// Execution contract describes that how quantum circuit
/// will be executed. This is a synchronized operation because of 
/// simulation is a CPU bound task. The async context will be present in @ the server side
///
pub trait ExecContract {
    /// Same with a name from [Caps] this is a public short name of backend
    fn name(&self) -> &'static str;
    fn caps(&self) -> Caps;
    /// Run scheme [request.shots] times & then call
    /// a measurement routines if it necessary
    fn run(&self, request: ExecRequest<'_>) -> Result<ExecResult, BackendError>;
}
