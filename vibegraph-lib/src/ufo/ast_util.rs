use rustpython_ast::Visitor;
use rustpython_parser::ast::{self, Ranged};
use rustpython_parser::{parse, Mode, ParseError};
use std::collections::HashSet;
use thiserror::Error;

/// Parse Python source into a list of top-level statements.
pub(crate) fn parse_stmts(src: &str) -> Result<Vec<ast::Stmt>, ParseError> {
    match parse(src, Mode::Module, "<ufo>")? {
        ast::Mod::Module(ast::ModModule { body, .. }) => Ok(body),
        _ => Ok(vec![]),
    }
}

/// The module-level `NAME = value` assignments of a UFO file, in file order, as
/// `(NAME, value)`. An assignment to anything but a bare name (loop_sm's
/// `b.counterterm = ...`) is skipped.
pub(crate) fn named_assignments(stmts: &[ast::Stmt]) -> impl Iterator<Item = (&str, &ast::Expr)> {
    stmts.iter().filter_map(|stmt| {
        let ast::Stmt::Assign(ast::StmtAssign { targets, value, .. }) = stmt else {
            return None;
        };
        let ast::Expr::Name(ast::ExprName { id, .. }) = targets.first()? else {
            return None;
        };
        Some((id.as_str(), value.as_ref()))
    })
}

/// The module-level `NAME = Ctor(...)` assignments of a UFO file for one
/// constructor name `ctor` (bare or `module.Ctor`), in file order, as
/// `(NAME, keyword arguments)`.
pub(crate) fn constructor_calls<'a>(
    stmts: &'a [ast::Stmt],
    ctor: &'a str,
) -> impl Iterator<Item = (&'a str, &'a [ast::Keyword])> + 'a {
    named_assignments(stmts).filter_map(move |(name, value)| {
        let ast::Expr::Call(ast::ExprCall { func, keywords, .. }) = value else {
            return None;
        };
        (call_func_name(func) == Some(ctor)).then_some((name, keywords.as_slice()))
    })
}

/// The names assigned `Ctor(...)` (bare or `module.Ctor`) inside an `if`/`elif`/
/// `else` statement of a UFO file, at any nesting depth, in file order.
///
/// These are the definitions [`constructor_calls`] does not see: which branch
/// runs depends on Python evaluated at import time.
fn conditional_constructor_names<'a>(stmts: &'a [ast::Stmt], ctor: &str) -> Vec<&'a str> {
    fn walk<'a>(body: &'a [ast::Stmt], ctor: &str, inside_if: bool, out: &mut Vec<&'a str>) {
        for stmt in body {
            match stmt {
                ast::Stmt::If(ast::StmtIf { body, orelse, .. }) => {
                    walk(body, ctor, true, out);
                    walk(orelse, ctor, true, out);
                }
                ast::Stmt::Assign(ast::StmtAssign { targets, value, .. }) if inside_if => {
                    if let (
                        Some(ast::Expr::Name(ast::ExprName { id, .. })),
                        ast::Expr::Call(call),
                    ) = (targets.first(), value.as_ref())
                    {
                        if call_func_name(&call.func) == Some(ctor) {
                            out.push(id.as_str());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(stmts, ctor, false, &mut out);
    out
}

/// [`conditional_constructor_names`] as one quoted, comma-separated list for an
/// error message, or `None` when nothing is defined conditionally.
pub(crate) fn conditional_definitions(stmts: &[ast::Stmt], ctor: &str) -> Option<String> {
    let names = conditional_constructor_names(stmts, ctor);
    (!names.is_empty()).then(|| {
        names
            .iter()
            .map(|n| format!("'{n}'"))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

/// A `Ctor(...)` call the readers of a UFO file do not see.
pub(crate) struct UnreadCall {
    /// The call's `name` field where it is a string literal, otherwise the
    /// variable a statement directly assigns it to.
    pub(crate) name: Option<String>,
    /// The byte offset of the call in the source.
    pub(crate) offset: usize,
}

/// Every `ctor(...)` call (bare or `module.ctor`) in `stmts` other than the value
/// of a module-level `NAME = ctor(...)`, which is the one form
/// [`named_assignments`] yields: under any compound statement, in a function or
/// class body, in a comprehension, as an argument, or assigned to an attribute.
pub(crate) fn unread_constructor_calls(stmts: &[ast::Stmt], ctor: &str) -> Vec<UnreadCall> {
    let mut finder = CallFinder {
        ctor,
        variable: None,
        calls: Vec::new(),
    };
    for stmt in stmts {
        match named_assignments(std::slice::from_ref(stmt)).next() {
            Some((_, ast::Expr::Call(call))) if call_func_name(&call.func) == Some(ctor) => {
                finder.generic_visit_expr_call(call.clone());
            }
            _ => finder.visit_stmt(stmt.clone()),
        }
    }
    finder.calls
}

/// Collects the `ctor(...)` calls of the nodes it visits. The generated visitor
/// does not descend into arguments' defaults, keywords, comprehensions, `with`
/// items or `match` cases, so those are walked here.
struct CallFinder<'a> {
    ctor: &'a str,
    /// The variable the statement being visited assigns its value to.
    variable: Option<String>,
    calls: Vec<UnreadCall>,
}

impl Visitor for CallFinder<'_> {
    fn visit_stmt_assign(&mut self, node: ast::StmtAssign) {
        self.variable = node
            .targets
            .first()
            .and_then(extract_name)
            .map(str::to_owned);
        self.generic_visit_stmt_assign(node);
        self.variable = None;
    }

    fn visit_expr_call(&mut self, node: ast::ExprCall) {
        let variable = self.variable.take();
        if call_func_name(&node.func) == Some(self.ctor) {
            self.calls.push(UnreadCall {
                name: get_kwarg(&node.keywords, "name")
                    .and_then(extract_string)
                    .or(variable),
                offset: node.range().start().to_usize(),
            });
        }
        self.generic_visit_expr_call(node);
    }

    fn visit_arguments(&mut self, node: ast::Arguments) {
        for arg in node
            .posonlyargs
            .into_iter()
            .chain(node.args)
            .chain(node.kwonlyargs)
        {
            if let Some(default) = arg.default {
                self.visit_expr(*default);
            }
        }
    }

    fn visit_keyword(&mut self, node: ast::Keyword) {
        self.visit_expr(node.value);
    }

    fn visit_comprehension(&mut self, node: ast::Comprehension) {
        self.visit_expr(node.iter);
        for condition in node.ifs {
            self.visit_expr(condition);
        }
    }

    fn visit_withitem(&mut self, node: ast::WithItem) {
        self.visit_expr(node.context_expr);
    }

    fn visit_match_case(&mut self, node: ast::MatchCase) {
        if let Some(guard) = node.guard {
            self.visit_expr(*guard);
        }
        for stmt in node.body {
            self.visit_stmt(stmt);
        }
    }
}

/// Extract a string constant from an expression.
pub(crate) fn extract_str(expr: &ast::Expr) -> Option<&str> {
    if let ast::Expr::Constant(ast::ExprConstant {
        value: ast::Constant::Str(s),
        ..
    }) = expr
    {
        Some(s.as_str())
    } else {
        None
    }
}

/// Extract a string from an expression: a literal, or literals joined by `+`
/// (UFO files write a long value as `'...' + '...'` across lines).
pub(crate) fn extract_string(expr: &ast::Expr) -> Option<String> {
    match expr {
        ast::Expr::BinOp(ast::ExprBinOp {
            left,
            op: ast::Operator::Add,
            right,
            ..
        }) => Some(extract_string(left)? + &extract_string(right)?),
        _ => extract_str(expr).map(str::to_owned),
    }
}

/// Extract an integer constant from an expression, handling unary negation.
pub(crate) fn extract_int(expr: &ast::Expr) -> Option<i64> {
    use num_traits::ToPrimitive;
    match expr {
        ast::Expr::Constant(ast::ExprConstant {
            value: ast::Constant::Int(i),
            ..
        }) => i.to_i64(),
        ast::Expr::UnaryOp(ast::ExprUnaryOp {
            op: ast::UnaryOp::USub,
            operand,
            ..
        }) => extract_int(operand).map(|n| -n),
        _ => None,
    }
}

/// Extract a float/int constant from an expression, handling unary negation
/// and simple binary arithmetic (including fractional charges like `2/3`).
pub(crate) fn extract_float(expr: &ast::Expr) -> Option<f64> {
    match expr {
        ast::Expr::Constant(ast::ExprConstant {
            value: ast::Constant::Float(f),
            ..
        }) => Some(*f),
        ast::Expr::Constant(ast::ExprConstant {
            value: ast::Constant::Int(_),
            ..
        }) => extract_int(expr).map(|n| n as f64),
        ast::Expr::UnaryOp(ast::ExprUnaryOp {
            op: ast::UnaryOp::USub,
            operand,
            ..
        }) => extract_float(operand).map(|f| -f),
        ast::Expr::BinOp(ast::ExprBinOp {
            left, op, right, ..
        }) => {
            let l = extract_float(left)?;
            let r = extract_float(right)?;
            match op {
                ast::Operator::Div => Some(l / r),
                ast::Operator::Mult => Some(l * r),
                ast::Operator::Add => Some(l + r),
                ast::Operator::Sub => Some(l - r),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Extract a bare identifier name from an expression.
pub(crate) fn extract_name(expr: &ast::Expr) -> Option<&str> {
    if let ast::Expr::Name(ast::ExprName { id, .. }) = expr {
        Some(id.as_str())
    } else {
        None
    }
}

/// Extract `(object, attribute)` from an `Obj.attr` expression.
pub(crate) fn extract_attr(expr: &ast::Expr) -> Option<(&str, &str)> {
    if let ast::Expr::Attribute(ast::ExprAttribute { value, attr, .. }) = expr {
        let obj = extract_name(value)?;
        Some((obj, attr.as_str()))
    } else {
        None
    }
}

/// Find a keyword argument by name in a keyword list.
pub(crate) fn get_kwarg<'a>(kws: &'a [ast::Keyword], name: &str) -> Option<&'a ast::Expr> {
    kws.iter()
        .find(|kw| kw.arg.as_deref().map(|a| a == name).unwrap_or(false))
        .map(|kw| &kw.value)
}

/// Get a keyword argument as a boolean (`True`/`False` literals).
pub(crate) fn kwarg_bool(kws: &[ast::Keyword], name: &str) -> Option<bool> {
    match get_kwarg(kws, name)? {
        ast::Expr::Constant(ast::ExprConstant {
            value: ast::Constant::Bool(b),
            ..
        }) => Some(*b),
        _ => None,
    }
}

/// Get the function name from a Call expression (handles bare names and `mod.name` attributes).
pub(crate) fn call_func_name(expr: &ast::Expr) -> Option<&str> {
    match expr {
        ast::Expr::Name(ast::ExprName { id, .. }) => Some(id.as_str()),
        ast::Expr::Attribute(ast::ExprAttribute { attr, .. }) => Some(attr.as_str()),
        _ => None,
    }
}

/// A field of a UFO object that is absent or not in the form the loader reads.
///
/// The required fields are those of each class's `require_args` in UFO's
/// `object_library.py` (`mg5amcnlo/models/sm/object_library.py`): positional
/// constructor parameters without a default, so a model missing one does not
/// import in MadGraph either.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum FieldError {
    #[error("{object} '{name}' has no `{field}`, which UFO's object_library requires")]
    Missing {
        object: &'static str,
        name: String,
        field: &'static str,
    },
    #[error("{object} '{name}': `{field}` must be {expected}")]
    Malformed {
        object: &'static str,
        name: String,
        field: &'static str,
        expected: &'static str,
    },
    #[error("{object} '{name}' is defined twice")]
    Duplicate { object: &'static str, name: String },
}

/// The keyword arguments of one UFO constructor call, read field by field with
/// errors naming the object (`object` its class, `name` its Python variable).
pub(crate) struct Fields<'a> {
    object: &'static str,
    name: &'a str,
    keywords: &'a [ast::Keyword],
}

impl<'a> Fields<'a> {
    pub(crate) fn new(object: &'static str, name: &'a str, keywords: &'a [ast::Keyword]) -> Self {
        Fields {
            object,
            name,
            keywords,
        }
    }

    pub(crate) fn malformed(&self, field: &'static str, expected: &'static str) -> FieldError {
        FieldError::Malformed {
            object: self.object,
            name: self.name.to_owned(),
            field,
            expected,
        }
    }

    /// The expression given for `field`, if any.
    pub(crate) fn optional(&self, field: &str) -> Option<&'a ast::Expr> {
        get_kwarg(self.keywords, field)
    }

    /// The expression given for `field`, refused when absent.
    pub(crate) fn required(&self, field: &'static str) -> Result<&'a ast::Expr, FieldError> {
        self.optional(field).ok_or_else(|| FieldError::Missing {
            object: self.object,
            name: self.name.to_owned(),
            field,
        })
    }

    /// A required string literal.
    pub(crate) fn str(&self, field: &'static str) -> Result<String, FieldError> {
        extract_string(self.required(field)?).ok_or_else(|| self.malformed(field, "a string"))
    }

    /// A required integer literal.
    pub(crate) fn int(&self, field: &'static str) -> Result<i64, FieldError> {
        extract_int(self.required(field)?).ok_or_else(|| self.malformed(field, "an integer"))
    }

    /// A required integer literal that fits an `i32`.
    pub(crate) fn int32(&self, field: &'static str) -> Result<i32, FieldError> {
        i32::try_from(self.int(field)?).map_err(|_| self.malformed(field, "an integer"))
    }

    /// A required list of integer literals that each fit an `i32`
    /// (`lhacode = [ 3 ]`, `spins = [ 2, 2, 3 ]`).
    pub(crate) fn int32_list(&self, field: &'static str) -> Result<Vec<i32>, FieldError> {
        const EXPECTED: &str = "a list of integers";
        let ast::Expr::List(ast::ExprList { elts, .. }) = self.required(field)? else {
            return Err(self.malformed(field, EXPECTED));
        };
        elts.iter()
            .map(|e| {
                extract_int(e)
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(|| self.malformed(field, EXPECTED))
            })
            .collect()
    }

    /// An optional integer literal: `None` when absent, refused when present in
    /// another form.
    pub(crate) fn opt_int32(&self, field: &'static str) -> Result<Option<i32>, FieldError> {
        self.optional(field)
            .map(|e| {
                extract_int(e)
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(|| self.malformed(field, "an integer"))
            })
            .transpose()
    }

    /// A required `module.name` reference into `module`, returning `name`.
    pub(crate) fn reference(
        &self,
        field: &'static str,
        module: &str,
        expected: &'static str,
    ) -> Result<String, FieldError> {
        match extract_attr(self.required(field)?) {
            Some((m, attr)) if m == module => Ok(attr.to_owned()),
            _ => Err(self.malformed(field, expected)),
        }
    }
}

/// The names a UFO file has defined so far for one kind of object, refusing a
/// repeat of either the UFO `name` or the Python variable. The loader keys
/// each collection by one of the two, so a repeat would leave one definition
/// silently replacing the other.
pub(crate) struct UniqueNames {
    object: &'static str,
    names: HashSet<String>,
    variables: HashSet<String>,
}

impl UniqueNames {
    pub(crate) fn new(object: &'static str) -> Self {
        UniqueNames {
            object,
            names: HashSet::new(),
            variables: HashSet::new(),
        }
    }

    /// Record the object `name` assigned to `variable`, refusing either seen
    /// before.
    pub(crate) fn insert(&mut self, variable: &str, name: &str) -> Result<(), FieldError> {
        let repeated = if !self.names.insert(name.to_owned()) {
            name
        } else if !self.variables.insert(variable.to_owned()) {
            variable
        } else {
            return Ok(());
        };
        Err(FieldError::Duplicate {
            object: self.object,
            name: repeated.to_owned(),
        })
    }
}
