//! Value strings whose value is a Laurent series in the dimensional regulator.

use std::collections::HashMap;

use num_complex::Complex64;

use crate::oneloop::laurent::Laurent;
use crate::ufo::expr::{collect_deps, eval, BinOp, Expr, Func};

/// One ordinary expression per order of `double_pole/ε² + single_pole/ε +
/// finite`; `None` is an order that is absent, i.e. exactly zero.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LaurentExpr {
    pub(crate) double_pole: Option<Expr>,
    pub(crate) single_pole: Option<Expr>,
    pub(crate) finite: Option<Expr>,
}

/// A value string that is not linear in the counterterm parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NonLinear;

impl LaurentExpr {
    pub(super) fn constant(finite: Expr) -> Self {
        LaurentExpr {
            finite: Some(finite),
            ..LaurentExpr::default()
        }
    }

    pub(super) fn orders(&self) -> [&Option<Expr>; 3] {
        [&self.double_pole, &self.single_pole, &self.finite]
    }

    /// Whether some order below `ε⁰` is present.
    pub(crate) fn has_pole(&self) -> bool {
        self.double_pole.is_some() || self.single_pole.is_some()
    }

    /// The parameters any order reads.
    pub(super) fn deps(&self) -> Vec<String> {
        let mut deps = Vec::new();
        for expr in self.orders().into_iter().flatten() {
            collect_deps(expr, &mut deps);
        }
        deps
    }

    pub(super) fn eval(&self, params: &HashMap<String, Complex64>) -> Laurent {
        let [double_pole, single_pole, finite] = self.orders().map(|order| {
            order
                .as_ref()
                .map_or(Complex64::ZERO, |expr| eval(expr, params))
        });
        Laurent {
            double_pole,
            single_pole,
            finite,
        }
    }

    fn map(self, f: impl Fn(Expr) -> Expr) -> Self {
        LaurentExpr {
            double_pole: self.double_pole.map(&f),
            single_pole: self.single_pole.map(&f),
            finite: self.finite.map(&f),
        }
    }

    /// Order by order, `f(a, b)` where both sides have the order and `left` or
    /// `right` where one does.
    fn zip(
        self,
        rhs: Self,
        f: impl Fn(Expr, Expr) -> Expr,
        left: impl Fn(Expr) -> Expr,
        right: impl Fn(Expr) -> Expr,
    ) -> Self {
        let at = |a: Option<Expr>, b: Option<Expr>| match (a, b) {
            (Some(a), Some(b)) => Some(f(a, b)),
            (Some(a), None) => Some(left(a)),
            (None, Some(b)) => Some(right(b)),
            (None, None) => None,
        };
        LaurentExpr {
            double_pole: at(self.double_pole, rhs.double_pole),
            single_pole: at(self.single_pole, rhs.single_pole),
            finite: at(self.finite, rhs.finite),
        }
    }

    /// The series of `expr`, in which a name in `ct_parameters` stands for that
    /// parameter's series and everything else is independent of `ε`.
    ///
    /// The expression must be linear in the counterterm parameters. That is
    /// MadGraph's own condition for reading such a string (`treat_couplings`,
    /// `models/import_ufo.py`: each term holds exactly one counterterm
    /// parameter, never in a denominator). A term with none is part of the
    /// `ε⁰` coefficient here.
    pub(super) fn expand(
        expr: &Expr,
        ct_parameters: &HashMap<&str, &LaurentExpr>,
    ) -> Result<LaurentExpr, NonLinear> {
        let mut names = Vec::new();
        collect_deps(expr, &mut names);
        if !names.iter().any(|n| ct_parameters.contains_key(n.as_str())) {
            return Ok(LaurentExpr::constant(expr.clone()));
        }
        let free = |e: &Expr| {
            let mut names = Vec::new();
            collect_deps(e, &mut names);
            !names.iter().any(|n| ct_parameters.contains_key(n.as_str()))
        };
        let expand = |e: &Expr| Self::expand(e, ct_parameters);
        let bin = |op, l: Expr, r: Expr| Expr::BinOp(op, Box::new(l), Box::new(r));
        let neg = |e: Expr| Expr::Neg(Box::new(e));
        match expr {
            Expr::Param(name) => Ok((*ct_parameters[name.as_str()]).clone()),
            Expr::Neg(inner) => Ok(expand(inner)?.map(neg)),
            Expr::BinOp(BinOp::Add, l, r) => {
                Ok(expand(l)?.zip(expand(r)?, |a, b| bin(BinOp::Add, a, b), |a| a, |b| b))
            }
            Expr::BinOp(BinOp::Sub, l, r) => {
                Ok(expand(l)?.zip(expand(r)?, |a, b| bin(BinOp::Sub, a, b), |a| a, neg))
            }
            Expr::BinOp(BinOp::Mul, l, r) if free(l) => {
                Ok(expand(r)?.map(|r| bin(BinOp::Mul, (**l).clone(), r)))
            }
            Expr::BinOp(op @ (BinOp::Mul | BinOp::Div), l, r) if free(r) => {
                Ok(expand(l)?.map(|l| bin(*op, l, (**r).clone())))
            }
            Expr::Call(func @ (Func::Conj | Func::Re | Func::Im), args) => {
                Ok(expand(&args[0])?.map(|a| Expr::Call(*func, vec![a])))
            }
            Expr::Cond(c, t, f) if free(c) => {
                let cond = |t: Expr, f: Expr| Expr::Cond(c.clone(), Box::new(t), Box::new(f));
                Ok(expand(t)?.zip(
                    expand(f)?,
                    cond,
                    |t| cond(t, Expr::Num(0.0)),
                    |f| cond(Expr::Num(0.0), f),
                ))
            }
            _ => Err(NonLinear),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ufo::expr::parse_loop_expr;

    /// `A = 3/ε + 5`, `B = 7/ε² + 11`, `x = 2`.
    fn series(text: &str) -> Result<Laurent, NonLinear> {
        let num = |x: f64| Some(Expr::Num(x));
        let a = LaurentExpr {
            double_pole: None,
            single_pole: num(3.0),
            finite: num(5.0),
        };
        let b = LaurentExpr {
            double_pole: num(7.0),
            single_pole: None,
            finite: num(11.0),
        };
        let ct = HashMap::from([("A", &a), ("B", &b)]);
        let params = HashMap::from([("x".to_owned(), Complex64::new(2.0, 0.0))]);
        LaurentExpr::expand(&parse_loop_expr(text).unwrap(), &ct).map(|e| e.eval(&params))
    }

    fn laurent(double_pole: f64, single_pole: f64, finite: f64) -> Laurent {
        let c = |x| Complex64::new(x, 0.0);
        Laurent {
            double_pole: c(double_pole),
            single_pole: c(single_pole),
            finite: c(finite),
        }
    }

    /// Each linear form against the series worked out by hand. An order read
    /// into its neighbour, a sign lost where only the subtrahend has an order,
    /// or a constant entering a pole changes a value.
    #[test]
    fn a_linear_value_expands_order_by_order() {
        for (text, expected) in [
            ("x", laurent(0.0, 0.0, 2.0)),
            ("A", laurent(0.0, 3.0, 5.0)),
            ("x*A/4", laurent(0.0, 1.5, 2.5)),
            ("A*x", laurent(0.0, 6.0, 10.0)),
            ("A - x*B", laurent(-14.0, 3.0, -17.0)),
            ("-(x*(A + B))", laurent(-14.0, -6.0, -32.0)),
            ("1 + A", laurent(0.0, 3.0, 6.0)),
            ("cond(x, A, B)", laurent(7.0, 0.0, 11.0)),
            ("cond(x - 2, A, B)", laurent(0.0, 3.0, 5.0)),
            ("complexconjugate(A)", laurent(0.0, 3.0, 5.0)),
        ] {
            assert_eq!(series(text), Ok(expected), "{text}");
        }
    }

    /// Products, denominators, powers and general functions of a series are
    /// refused, not evaluated at one of its orders.
    #[test]
    fn a_value_not_linear_in_the_counterterm_parameters_is_refused() {
        for text in ["A*B", "x/A", "A**2", "cmath.sqrt(A)", "cond(A, 1, 2)"] {
            assert_eq!(series(text), Err(NonLinear), "{text}");
        }
    }
}
