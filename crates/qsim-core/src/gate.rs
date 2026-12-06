//!
//! This module presents a standard quantum gates enum and the [Controlled] decorator
//! 
use crate::qubit::Qubit;

/// 
/// Stantard gate framwework. Operands are store in [crate::Instruction::Gate]
/// 
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StdGate {
    Id,
    H,
    X,
    Y,
    Z,
    S,
    Sdg,
    T,
    Tdg,
    Sx,
    Rx(f64),
    Ry(f64),
    Rz(f64),
    P(f64),
    U3 {
        theta: f64,
        phi: f64,
        lam: f64,
    },
    Swap,
}

impl StdGate {
    pub fn arity(&self) -> usize {
        match self {
            StdGate::Swap => 2,
            _ => 1,
        }
    }

    /// Returns a real parameter count which gate have 
    pub fn get_param_count(&self) -> usize {
        match self {
            StdGate::Rx(_) | StdGate::Ry(_) | StdGate::Rz(_) | StdGate::P(_) => 1,
            StdGate::U3 { .. } => 3,
            _ => 0,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            StdGate::Id => "id",
            StdGate::H => "h",
            StdGate::X => "x",
            StdGate::Y => "y",
            StdGate::Z => "z",
            StdGate::S => "s",
            StdGate::Sdg => "sdg",
            StdGate::T => "t",
            StdGate::Tdg => "tdg",
            StdGate::Sx => "sx",
            StdGate::Rx(_) => "rx",
            StdGate::Ry(_) => "ry",
            StdGate::Rz(_) => "rz",
            StdGate::P(_) => "p",
            StdGate::U3 { .. } => "u3",
            StdGate::Swap => "swap",
        }
    }
}

///
/// Controlled qubit state
///
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlState {
    /// Control by |1) e.g. CNOT/CCX
    ActiveHigh,
    /// Control by |0)
    ActiveLow,
}

///
/// Controlled qubit used by decorator
///
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub qubit: Qubit,
    pub state: ControlState,
}

impl Control {
    /// Control by |1)
    pub fn high(qubit: Qubit) -> Self {
        Control {
            qubit,
            state: ControlState::ActiveHigh,
        }
    }
}

/// 
/// Gate specification without qubit shots
/// 
#[derive(Clone, Debug, PartialEq)]
pub enum GateSpec {
    Std(StdGate),
    /// Standard gate controlled by one or mode qubits 
    Controlled {
        base: StdGate,
        controls: Vec<Control>,
    },
}

impl GateSpec {
    pub fn get_target_count(&self) -> usize {
        match self {
            GateSpec::Std(g) => g.arity(),
            GateSpec::Controlled { base, .. } => base.arity(),
        }
    }

    pub fn get_name(&self) -> String {
        match self {
            GateSpec::Std(g) => g.name().to_string(),
            GateSpec::Controlled { base, .. } => match base {
                StdGate::X => "cx".to_string(),
                StdGate::Y => "cy".to_string(),
                StdGate::Z => "cz".to_string(),
                StdGate::H => "ch".to_string(),
                other => format!("c({})", other.name()),
            },
        }
    }
}
