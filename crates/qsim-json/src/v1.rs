//!
//! Actual format from previous project - the v1 circuit json model format
//!
//! Describes a circuit as a list of instructions with gate names
//! Module accepts this format and reinterpret it as a [core::Circuit]
//!
use serde::Deserialize;
use thiserror::Error;

use qsim_core::backend::Counts;
use qsim_core::circuit::Circuit;
use qsim_core::error::CoreError;
use qsim_core::gate::StdGate;

#[derive(Debug, Error)]
pub enum JsonError {
    #[error("Format Error: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("Build Error: {0}")]
    Core(#[from] CoreError),

    #[error("Instruction [{name}] is not supported")]
    UnsupportedOperation { name: String },

    #[error("Instrction Error: {operation} failed by {reason}")]
    BadTerm { operation: String, reason: String },
}

/// Parsed v1 quantum circuit and run request details
#[derive(Clone, Debug)]
pub struct Parsedv1 {
    pub circuit: Circuit,
    pub shots: u64,
}

///
/// Circuit model based on v1 manifest
///
#[derive(Clone, Debug, Deserialize)]
pub struct CircuitModelv1 {
    #[serde(rename = "qNum")]
    pub q_num: u32,
    #[serde(default = "default_shots")]
    pub shots: u64,
    /// Still alive?
    #[serde(rename = "qStates", default)]
    pub q_states: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub gates: Vec<GateModelv1>,
}

fn default_shots() -> u64 {
    1024
}

#[derive(Clone, Debug, Deserialize)]
pub struct GateModelv1 {
    pub operation: String,
    #[serde(default)]
    pub qbits: Vec<TermModelv1>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TermModelv1 {
    pub target: Option<u32>,
    #[serde(default)]
    pub control: Option<Vec<u32>>,
    /// Rotation angle rx/ry/rz or θ, φ, λ.
    #[serde(default)]
    pub rotation: Option<RotationArg>,
    #[serde(default)]
    pub phase: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum RotationArg {
    Scalar(f64),
    Triple([f64; 3]),
}

///
/// Tries to parse quantum circuit from json string 
/// Returns [Parsedv1] on success, for else the occured deserialization error
///
pub fn parse_v1_str(input: &str) -> Result<Parsedv1, JsonError> {
    let doc: CircuitModelv1 = serde_json::from_str(input)?;
    parse_v1(&doc)
}

///
/// Tries to parse quantum circuit based on Deserialized v1 circuit model
/// Returns [Parsedv1] on success, for else the occured deserialization error
///
pub fn parse_v1(doc: &CircuitModelv1) -> Result<Parsedv1, JsonError> {
    let mut builder = Circuit::builder_bits_exact(doc.q_num, doc.q_num);
    for gate in &doc.gates {
        for term in &gate.qbits {
            push_term(&mut builder, &gate.operation, term)?;
        }
    }
    let circuit = builder.build()?;
    Ok(Parsedv1 {
        circuit,
        shots: doc.shots,
    })
}

///
/// Extracts (or matches by string) occured gate in the circuit including params  
/// Returns [StdGate] on success, for else the occured deserialization error
///
fn std_gate_for(operation: &str, term: &TermModelv1) -> Result<StdGate, JsonError> {
    let bad = |reason: &str| JsonError::BadTerm {
        operation: operation.to_string(),
        reason: reason.to_string(),
    };
    match operation {
        "id" => Ok(StdGate::Id),
        "h" => Ok(StdGate::H),
        "x" => Ok(StdGate::X),
        "y" => Ok(StdGate::Y),
        "z" => Ok(StdGate::Z),
        "s" => Ok(StdGate::S),
        "sdg" => Ok(StdGate::Sdg),
        "t" => Ok(StdGate::T),
        "tdg" => Ok(StdGate::Tdg),
        "sx" => Ok(StdGate::Sx),
        "rx" => Ok(StdGate::Rx(scalar_rotation(term)?)),
        "ry" => Ok(StdGate::Ry(scalar_rotation(term)?)),
        "rz" => Ok(StdGate::Rz(scalar_rotation(term)?)),
        "p" | "u1" => Ok(StdGate::P(scalar_rotation(term)?)),
        "swap" => Ok(StdGate::Swap),
        "u" | "u3" => match term.rotation {
            Some(RotationArg::Triple([theta, phi, lam])) => Ok(StdGate::U3 { theta, phi, lam }),
            Some(RotationArg::Scalar(_)) => {
                Err(bad("Parameter [u] expects a three of θ, φ, λ in the rotation field"))
            }
            None => Err(bad("Нет поля rotation")),
        },
        other => Err(JsonError::UnsupportedOperation {
            name: other.to_string(),
        }),
    }
}

fn scalar_rotation(term: &TermModelv1) -> Result<f64, JsonError> {
    match term.rotation {
        Some(RotationArg::Scalar(v)) => Ok(v),
        Some(RotationArg::Triple(_)) => Err(JsonError::BadTerm {
            operation: "rotation".to_string(),
            reason: "The once 64-bit float was expected, but rotation vector has given".to_string(),
        }),
        None => Err(JsonError::BadTerm {
            operation: "rotation".to_string(),
            reason: "No rotation".to_string(),
        }),
    }
}

///
/// Single term pushes into instruction list of builder
///
fn push_term(
    builder: &mut qsim_core::circuit::CircuitBuilder,
    operation: &str,
    term: &TermModelv1,
) -> Result<(), JsonError> {
    match operation {
        "Measure" => {
            let controls = term.control.as_deref().unwrap_or(&[]);
            if controls.is_empty() {
                return Err(JsonError::BadTerm {
                    operation: operation.to_string(),
                    reason: "[measure] instruction expects not empty control".to_string(),
                });
            }
            for &c in controls {
                builder.measure(c, c);
            }
            Ok(())
        }
        "barrier" => {
            let controls = term.control.as_deref().unwrap_or(&[]);
            if controls.is_empty() {
                return Err(JsonError::BadTerm {
                    operation: operation.to_string(),
                    reason: "[barrier] expects not empty control".to_string(),
                });
            }
            builder.barrier(controls);
            Ok(())
        }
        "initialize" => {
            // Previous project semantic is here...
            // target belongs to the [0; 1] segment and returns |0) or |1) for each qbit 
            // from the control term and reset [+ X]
            let Some(target) = term.target else {
                return Err(JsonError::BadTerm {
                    operation: operation.to_string(),
                    reason: "[initialize] expects 0 or 1".to_string(),
                });
            };
            let controls = term.control.as_deref().unwrap_or(&[]);
            if controls.is_empty() {
                return Err(JsonError::BadTerm {
                    operation: operation.to_string(),
                    reason: "[initialize] must be not empty".to_string(),
                });
            }
            for &q in controls {
                builder.reset(q);
                if target == 1 {
                    builder.x(q);
                }
            }
            Ok(())
        }
        _ => {
            let gate = std_gate_for(operation, term)?;
            let target = term.target.ok_or_else(|| JsonError::BadTerm {
                operation: operation.to_string(),
                reason: "target not specified!".to_string(),
            })?;
            let controls = term.control.as_deref().unwrap_or(&[]);
            if controls.is_empty() {
                if gate.arity() == 1 {
                    builder.try_push_gate(qsim_core::gate::GateSpec::Std(gate), vec![target])?;
                } else {
                    
                    let second = controls
                        .first()
                        .copied()
                        .ok_or_else(|| JsonError::BadTerm {
                            operation: operation.to_string(),
                            reason: "[gate/2] expects control with the second qubit"
                                .to_string(),
                        })?;
                    builder.try_push_gate(
                        qsim_core::gate::GateSpec::Std(gate),
                        vec![target, second],
                    )?;
                }
            } else if gate.arity() == 1 {
                builder.controlled(gate, controls, &[target]);
            } else {
                return Err(JsonError::BadTerm {
                    operation: operation.to_string(),
                    reason: "controlled gate isn't supported".to_string(),
                });
            }
            Ok(())
        }
    }
}

pub fn counts_to_json(counts: &Counts) -> serde_json::Value {
    serde_json::to_value(counts.0.clone()).unwrap_or_default()
}
