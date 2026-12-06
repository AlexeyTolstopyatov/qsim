//!
//! QSim/QLab simulator core definitions and interfaces are located here.
//! Core contains Quantum Circuit intermediate representation, Execution Requests and Contract
//!
//! Base principle operators and gates are presented as data and unions
//!
pub mod backend;
pub mod circuit;
pub mod error;
pub mod gate;
pub mod operator;
pub mod qubit;
pub mod templates;

pub use backend::BackendError;
pub use backend::Caps;
pub use backend::Counts;
pub use backend::ExecContract;
pub use backend::ExecRequest;
pub use backend::ExecResult;
pub use backend::RunOptions;
pub use circuit::Buildable;
pub use circuit::Circuit;
pub use circuit::CircuitBuilder;
pub use circuit::Instruction;
pub use error::CoreError;
pub use gate::Control;
pub use gate::ControlState;
pub use gate::GateSpec;
pub use gate::StdGate;
pub use operator::Observable;
pub use operator::Pauli;
pub use operator::PauliTerm;
pub use qubit::Bit;
pub use qubit::Qubit;
