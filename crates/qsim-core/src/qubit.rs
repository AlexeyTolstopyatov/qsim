//!
//! This module represents a new types which incapsulates used integers
//! in the computing/simulating procedures
//!
use serde::Deserialize;
use serde::Serialize;

/// Qubit index in the circuit bounds. Indexing starts from zero
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Qubit(pub u32);

///
/// Bit index in the circuit bounds. Indexing base = 0
///
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bit(pub u32);