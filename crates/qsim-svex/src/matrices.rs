//!
//! The matrixes for each standard gate 
//! (row-major and {2^k x 2^k} size 
//!

use crate::ZER0_COMPLEX;
use num_complex::Complex64;
use qsim_core::gate::StdGate;

pub const I: Complex64 = Complex64::new(1.0, 0.0);
pub const NEG_I: Complex64 = Complex64::new(-1.0, 0.0);
pub const IMAG: Complex64 = Complex64::new(0.0, 1.0);

pub fn matrix_of(gate: &StdGate) -> Vec<Complex64> {
    let c = std::f64::consts::FRAC_1_SQRT_2;

    match *gate {
        // Dereference the gate!
        StdGate::Id => vec![I, Complex64::new(0.0, 0.0), Complex64::new(0.0, 0.0), I],
        StdGate::H => vec![
            Complex64::new(c, 0.0),
            Complex64::new(c, 0.0),
            Complex64::new(c, 0.0),
            Complex64::new(-c, 0.0),
        ],
        StdGate::X => vec![Complex64::new(0.0, 0.0), I, I, Complex64::new(0.0, 0.0)],
        StdGate::Y => vec![
            ZER0_COMPLEX
            -IMAG,
            IMAG,
            ZER0_COMPLEX,
        ],
        StdGate::Z => vec![
            I, 
            ZER0_COMPLEX, 
            ZER0_COMPLEX, 
            NEG_I
        ],
        StdGate::S => vec![
            I, 
            ZER0_COMPLEX, 
            ZER0_COMPLEX, 
            IMAG
        ],
        StdGate::Sdg => vec![
            I, 
            ZER0_COMPLEX, 
            ZER0_COMPLEX, 
            -IMAG
        ],
        StdGate::T => {
            let phase = Complex64::from_polar(1.0, std::f64::consts::FRAC_PI_4);
            vec![
                I,
                ZER0_COMPLEX,
                ZER0_COMPLEX, 
                phase
            ]
        }
        StdGate::Tdg => {
            let phase = Complex64::from_polar(1.0, -std::f64::consts::FRAC_PI_4);
            vec![I, ZER0_COMPLEX, ZER0_COMPLEX, phase]
        }
        StdGate::Sx => {
            // (1/2) * [[1+i, 1-i], [1-i, 1+i]]
            let a = Complex64::new(0.5, 0.5);
            let b = Complex64::new(0.5, -0.5);
            vec![a, b, b, a]
        }
        StdGate::Rx(theta) => {
            let (s, c) = (theta / 2.0).sin_cos();
            vec![
                Complex64::new(c, 0.0),
                Complex64::new(0.0, -s),
                Complex64::new(0.0, -s),
                Complex64::new(c, 0.0),
            ]
        }
        StdGate::Ry(theta) => {
            let (s, c) = (theta / 2.0).sin_cos();
            vec![
                Complex64::new(c, 0.0),
                Complex64::new(-s, 0.0),
                Complex64::new(s, 0.0),
                Complex64::new(c, 0.0),
            ]
        }
        StdGate::Rz(theta) => {
            let e0 = Complex64::from_polar(1.0, -theta / 2.0);
            let e1 = Complex64::from_polar(1.0, theta / 2.0);
            vec![e0, ZER0_COMPLEX, ZER0_COMPLEX, e1]
        }
        StdGate::P(lambda) => {
            let phase = Complex64::from_polar(1.0, lambda);
            vec![I, ZER0_COMPLEX, ZER0_COMPLEX, phase]
        }
        StdGate::U3 { theta, phi, lam } => {
            let (s, c) = (theta / 2.0).sin_cos();
            let e_lam = Complex64::from_polar(1.0, lam);
            let e_phi = Complex64::from_polar(1.0, phi);
            vec![
                Complex64::new(c, 0.0),
                -e_lam * s,
                e_phi * s,
                e_phi * e_lam * c,
            ]
        }
        StdGate::Swap => vec![
            I,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            I,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            I,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            ZER0_COMPLEX,
            I,
        ],
    }
}
