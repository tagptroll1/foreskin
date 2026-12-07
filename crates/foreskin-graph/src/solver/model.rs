//! A linear program kept in plain data and solved with HiGHS (`Models/Solver/GoogleSolver.cs`).
//!
//! Keeping the model ourselves, instead of only handing it to the solver, is what lets us print
//! it: neither OR-Tools nor `good_lp` can list the constraints they were given.

use std::fmt;

use good_lp::{Expression, ProblemVariables, Solution, SolutionStatus, SolverModel, Variable, highs, variable};

/// Index of a variable in an [`LpModel`]. Every variable is bounded `0..infinity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct VarId(usize);

/// Index of a constraint in an [`LpModel`].
#[derive(Debug, Clone, Copy)]
pub(super) struct ConstraintId(usize);

#[derive(Debug)]
struct Constraint {
    terms: Vec<(VarId, f64)>,
    low: f64,
    high: f64,
}

/// Why no optimal solution was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LpFailure {
    Infeasible,
    Unbounded,
    /// Anything else, including a solution that is feasible but not proven optimal.
    Other(String),
}

impl fmt::Display for LpFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Infeasible => f.write_str("infeasible"),
            Self::Unbounded => f.write_str("unbounded"),
            Self::Other(reason) => write!(f, "not optimal: {reason}"),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct LpModel {
    names: Vec<String>,
    objective: Vec<f64>,
    constraints: Vec<Constraint>,
    /// Solution values; all zero until a solve succeeds, like the C# `SolutionValue`.
    values: Vec<f64>,
}

impl LpModel {
    pub fn make_var(&mut self, name: String) -> VarId {
        self.names.push(name);
        self.objective.push(0.0);
        self.values.push(0.0);
        VarId(self.names.len() - 1)
    }

    pub fn make_constraint(&mut self, low: f64, high: f64) -> ConstraintId {
        self.constraints.push(Constraint {
            terms: Vec::new(),
            low,
            high,
        });
        ConstraintId(self.constraints.len() - 1)
    }

    /// Sets (replaces, does not add to) the coefficient of a variable in a constraint.
    pub fn set_coefficient(&mut self, constraint: ConstraintId, var: VarId, coefficient: f64) {
        let terms = &mut self.constraints[constraint.0].terms;
        match terms.iter_mut().find(|(v, _)| *v == var) {
            Some(term) => term.1 = coefficient,
            None => terms.push((var, coefficient)),
        }
    }

    /// Sets (replaces) the coefficient of a variable in the objective.
    pub fn set_objective(&mut self, var: VarId, coefficient: f64) {
        self.objective[var.0] = coefficient;
    }

    pub fn value(&self, var: VarId) -> f64 {
        self.values[var.0]
    }

    /// Minimises the objective. Values are only stored for an optimal solution.
    pub fn solve(&mut self) -> Result<(), LpFailure> {
        let mut problem = ProblemVariables::new();
        let vars: Vec<Variable> = self.names.iter().map(|_| problem.add(variable().min(0.0))).collect();

        let objective: Expression = self
            .objective
            .iter()
            .zip(&vars)
            .filter(|(c, _)| **c != 0.0)
            .map(|(&c, &v)| c * v)
            .sum();
        let mut model = problem.minimise(objective).using(highs);

        for constraint in &self.constraints {
            let expression: Expression = constraint.terms.iter().map(|&(v, c)| c * vars[v.0]).sum();
            if constraint.low == constraint.high {
                model.add_constraint(expression.eq(constraint.low));
            } else {
                if constraint.low > f64::NEG_INFINITY {
                    model.add_constraint(expression.clone().geq(constraint.low));
                }
                if constraint.high < f64::INFINITY {
                    model.add_constraint(expression.leq(constraint.high));
                }
            }
        }

        let solution = model.solve().map_err(|error| match error {
            good_lp::ResolutionError::Infeasible => LpFailure::Infeasible,
            good_lp::ResolutionError::Unbounded => LpFailure::Unbounded,
            other => LpFailure::Other(other.to_string()),
        })?;
        if !matches!(solution.status(), SolutionStatus::Optimal) {
            return Err(LpFailure::Other(format!("{:?}", solution.status())));
        }
        self.values = vars.iter().map(|&v| solution.value(v)).collect();
        Ok(())
    }
}

/// A human-readable description of the constraints and variables (`GoogleSolver.ToString`).
impl fmt::Display for LpModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "== Constraints")?;
        for constraint in &self.constraints {
            let mut terms: Vec<_> = constraint.terms.iter().filter(|(_, c)| *c != 0.0).collect();
            terms.sort_by_key(|(v, _)| v.0);
            let line: Vec<String> = terms
                .iter()
                .map(|(v, c)| format!("{c} * {}", self.names[v.0]))
                .collect();
            writeln!(f, "{} → ({}, {})", line.join(" + "), constraint.low, constraint.high)?;
        }
        writeln!(f)?;
        writeln!(f)?;
        writeln!(f, "== Variables")?;
        for (name, value) in self.names.iter().zip(&self.values) {
            writeln!(f, "{name} = {value}")?;
        }
        Ok(())
    }
}
