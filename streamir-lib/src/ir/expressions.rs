use super::{StreamReference, Type, WindowReference};

#[derive(Debug, Clone)]
pub struct Expr {
    pub(crate) ty: Type,
    pub(crate) kind: ExprKind,
}

/// Represents the different kinds a expression can have
#[derive(Clone, Debug)]
pub enum ExprKind {
    /// A Constant
    Constant(Constant),
    /// An binary operation
    BinaryOperation(Operator, Box<Expr>, Box<Expr>),
    /// An unary operation
    UnaryOperation(Operator, Box<Expr>),
    /// An if-then-else operation
    Ite(Box<Expr>, Box<Expr>, Box<Expr>),
    /// An synchronous access to a stream
    SyncStreamAccess {
        /// with that stream reference
        target: StreamReference,
        /// with these parameters
        parameters: Vec<Expr>,
    },
    /// An synchronous access to a stream with an offset
    OffsetStreamAccess {
        /// with that stream reference
        target: StreamReference,
        /// the offset
        offset: u32,
        /// the default value of the access
        default: Box<Expr>,
        /// and these parameters
        parameters: Vec<Expr>,
    },
    /// An asynchronous access to a stream
    HoldStreamAccess {
        /// with that stream reference
        target: StreamReference,
        /// the default value of the access
        default: Box<Expr>,
        /// and these parameters
        parameters: Vec<Expr>,
    },
    /// An is fresh acess to a stream
    IsFresh {
        /// The target of the access
        target: StreamReference,
        /// and these parameters
        parameters: Vec<Expr>,
    },
    /// An get access to a stream
    GetAccess {
        /// the target of the access
        target: StreamReference,
        /// the default value of the access
        default: Box<Expr>,
        /// and these parameters
        parameters: Vec<Expr>,
    },
    /// The access to a window
    WindowAccess {
        /// the window aggregates of this stream
        target: StreamReference,
        /// the reference of the accessed sliding window
        window: WindowReference,
        /// the parameters
        parameters: Vec<Expr>,
        /// the default value (for e.g. average, min max window operations)
        default: Option<Box<Expr>>,
    },
    /// The cast to another type
    Cast(Type, Box<Expr>),
    /// The access of a parameter of a stream
    ParameterAccess(StreamReference, usize),
    /// A function call (with the given arguments)
    FunctionCall(Function, Vec<Expr>),
    /// The construction of a tuple expression
    Tuple(Vec<Expr>),
    /// The access of an element in a tuple
    TupleAccess(Box<Expr>, usize),
    /// The access to a parameter of a lambda expression
    LambdaParameterAccess(WindowReference, usize),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Copy)]
/// Represent the different functions usable in expressions
pub enum Function {
    /// The square root function
    Sqrt,
    /// The absolute value function
    Abs,
    /// The sinus function
    Sin,
    /// The arcsin function
    Arcsin,
    /// The cosinus function
    Cos,
    /// The arccos function
    Arccos,
    /// The tan function
    Tan,
    /// The arctan function
    Arctan,
    /// The minimum function
    Min,
    /// The maximum function
    Max,
}

/// Represents a constant of a stream expression
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum Constant {
    /// A string
    Str(String),
    /// A boolean
    Bool(bool),
    /// An unsigned integer
    UInt(u64, u16),
    /// A signed integer
    Int(i64, u16),
    /// A 32-bit floating point number
    Float32(f64),
    /// A 64-bit floating point number
    Float64(f64),
    /// A constant tuple
    Tuple(Vec<Constant>),
}

/// Represents a binary or unary operation in a stream expression
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Operator {
    /// Binary negation
    Not,
    /// Numeric negation
    Neg,
    /// Addition
    Add,
    /// Subtraction
    Sub,
    /// Multiplication
    Mul,
    /// Division
    Div,
    /// Modulo
    Rem,
    /// Power
    Pow,
    /// Binary and
    And,
    /// Binary or
    Or,
    /// Bitwise xor
    BitXor,
    /// Bitwise and
    BitAnd,
    /// Bitwise or
    BitOr,
    /// Bitwise not
    BitNot,
    /// left-shift
    Shl,
    /// right-shift
    Shr,
    /// equality test
    Eq,
    /// less-than test
    Lt,
    /// less-than or equal test
    Le,
    /// not-equal test
    Ne,
    /// greater or equal test
    Ge,
    /// greater-than test
    Gt,
}
