//!
//! Statevector simulation scripts
//!
//! Interpret of bitvector from 2^k complex amplitudes where k'bit 
//! defines a qubit. 
//! Bases on previous IBM Qiskit framework the vector will reinterpret 
//! as a low significant byte vector.
//! 
//! State-vectors submodule mustn't know about any infrastructure arond except 
//! the core definitions.
//!
mod apply;
mod expectation;
mod matrices;
mod statevec;

use num_complex::Complex64;
pub use statevec::StatevectorContract;

const ZER0_COMPLEX: Complex64 = Complex64::new(0.0, 0.0);
