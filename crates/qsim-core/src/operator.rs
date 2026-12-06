//!
//! Pauli string notation
//! First symbol is a 0 qubit same with a Qiskit notation, that's why
//! [XZ] means X @ the 1 and Z @ the 0 
//! 

use serde::Deserialize;
use serde::Serialize;

use crate::error::CoreError;
use crate::qubit::Qubit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pauli {
    I,
    X,
    Y,
    Z,
}

impl Pauli {
    pub fn label(self) -> char {
        match self {
            Pauli::I => 'I',
            Pauli::X => 'X',
            Pauli::Y => 'Y',
            Pauli::Z => 'Z',
        }
    }

    pub fn from_label(ch: char, label: &str) -> Result<Self, CoreError> {
        match ch {
            'I' | 'i' => Ok(Pauli::I),
            'X' | 'x' => Ok(Pauli::X),
            'Y' | 'y' => Ok(Pauli::Y),
            'Z' | 'z' => Ok(Pauli::Z),
            _ => Err(CoreError::InvalidPauliLabel {
                label: label.to_string(),
                ch,
            }),
        }
    }
}

///
/// Observable term
///
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PauliTerm {
    pub coefficient: f64,
    pub ops: Vec<(Qubit, Pauli)>,
}

impl PauliTerm {
    /// 
    /// Parses term from the string/float tuple e.g. ("XZI, 0.5)
    /// 
    pub fn parse(label: &str, coefficient: f64) -> Result<Self, CoreError> {
        let mut ops = Vec::new();
        let len = label
            .chars()
            .count();
        for (pos, ch) in label.chars().enumerate() {
            let pauli = Pauli::from_label(ch, label)?;
            if pauli != Pauli::I {
                let qubit = len - 1 - pos;
                ops.push((Qubit(qubit as u32), pauli));
            }
        }
        Ok(PauliTerm { coefficient, ops })
    }

    ///
    /// Observable scalar production
    ///
    pub fn identity(coefficient: f64) -> Self {
        PauliTerm {
            coefficient,
            ops: Vec::new(),
        }
    }

    pub fn z(qubit: Qubit) -> Self {
        PauliTerm {
            coefficient: 1.0,
            ops: vec![(qubit, Pauli::Z)],
        }
    }

    pub fn x(qubit: Qubit) -> Self {
        PauliTerm {
            coefficient: 1.0,
            ops: vec![(qubit, Pauli::X)],
        }
    }

    pub fn label(&self, qubit_cnt: u32) -> String {
        let mut chars = vec!['I'; qubit_cnt as usize];
        for (q, pauli) in &self.ops {
            if (q.0 as usize) < chars.len() {
                chars[q.0 as usize] = pauli.label();
            }
        }
        chars.iter().rev().collect()
    }
}

/// Sum of Pauli terms
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Observable {
    terms: Vec<PauliTerm>,
}

impl Observable {
    pub fn new() -> Self {
        Observable { terms: Vec::new() }
    }

    ///
    /// Observable from single Pauli term with 1
    /// 
    pub fn from_label(label: &str) -> Result<Self, CoreError> {
        Ok(Observable::from_term(PauliTerm::parse(label, 1.0)?))
    }

    pub fn from_term(term: PauliTerm) -> Self {
        Observable { terms: vec![term] }
    }

    ///
    /// Adds term
    ///
    pub fn with_term(mut self, term: PauliTerm) -> Self {
        self.terms.push(term);
        self
    }

    ///
    /// Appends term changing the observable in place
    ///
    pub fn push_term(&mut self, term: PauliTerm) {
        self.terms.push(term);
    }

    pub fn get_terms(&self) -> &[PauliTerm] {
        &self.terms
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    ///
    /// Required qubit count (max ++i)
    /// 
    pub fn num_qubits(&self) -> Option<u32> {
        self.terms
            .iter()
            .flat_map(|t| t.ops.iter())
            .map(|(q, _)| q.0 + 1)
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_places_rightmost_char_on_qubit_zero() {
        let term = PauliTerm::parse("XZ", -0.5).unwrap();
        assert_eq!(term.coefficient, -0.5);
        assert_eq!(term.ops, vec![(Qubit(1), Pauli::X), (Qubit(0), Pauli::Z)]);
    }

    #[test]
    fn identity_chars_are_skipped() {
        let term = PauliTerm::parse("IZ", 1.0).unwrap();
        assert_eq!(term.ops, vec![(Qubit(0), Pauli::Z)]);
    }

    #[test]
    fn label_round_trips_through_parse() {
        let label = "XYZ";
        let term = PauliTerm::parse(label, 2.0).unwrap();
        assert_eq!(term.label(3), label);
    }

    #[test]
    fn invalid_symbol_is_rejected() {
        let err = PauliTerm::parse("XW", 1.0).unwrap_err();
        assert!(matches!(err, CoreError::InvalidPauliLabel { ch: 'W', .. }));
    }

    #[test]
    fn empty_label_gives_identity_term() {
        let term = PauliTerm::parse("", 3.0).unwrap();
        assert!(term.ops.is_empty());
        assert_eq!(term.coefficient, 3.0);
    }

    #[test]
    fn observable_reports_num_qubits() {
        let obs = Observable::from_label("XZ")
            .unwrap()
            .with_term(PauliTerm::x(Qubit(0)));
        assert_eq!(obs.num_qubits(), Some(2));
        assert_eq!(obs.get_terms().len(), 2);
    }

    #[test]
    fn empty_observable_has_no_qubits() {
        let obs = Observable::new();
        assert!(obs.is_empty());
        assert_eq!(obs.num_qubits(), None);
    }
}
