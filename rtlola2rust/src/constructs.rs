use std::path::{Path, PathBuf};

use itertools::Itertools;
use streamir_lib::{
    formatter::{
        files::{FilesFormatter, Requirement},
        types::TypeFormatter,
    },
    ir::{InputReference, OutputReference, StreamReference, Type},
};

use crate::RustFormatter;

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
/// Sorts the construct in the resulting files
///
/// Constructs with keys listed higher at the enum declaration below are sorted higher in the resulting output files.
pub enum RequirementKey {
    Import(String),
    StreamBuffer,
    DynamicStreamBuffer,
    InstanceStreamBuffer,
    EventStruct,
    VerdictStruct,
    ExprFunction(usize),
    StreamMemory,
    Cycle,
    StreamAccess(StreamAccessType),
    Statement(StatementType),
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub enum StreamAccessType {
    SyncAccess(StreamReference),
    OffsetAccess(StreamReference),
    Hold(StreamReference),
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub enum StatementType {
    Input(InputReference),
    Eval(OutputReference),
}

impl FilesFormatter for RustFormatter {
    type Key = RequirementKey;

    fn get_construct_store(&self) -> &streamir_lib::formatter::files::ConstructStore<Self> {
        &self.construct_store
    }
}

/// Trait to represent the definition of a function
///
/// Use `RustFormatter.call_function()` to add the function as a requirement to the store and return the expression for calling the function.
pub(crate) trait FunctionDefinition {
    /// The name of the function
    fn name(&self, _f: &RustFormatter) -> String;

    /// The struct this function is a method of (or None if not a method)
    fn method_of(&self, _f: &RustFormatter) -> Option<String> {
        None
    }

    /// The arguments of this function. A list of argument name-type pairs.
    fn arguments(&self, _f: &RustFormatter) -> Vec<(String, RustType)> {
        Vec::new()
    }

    /// The return type of the function
    fn returns(&self, _f: &RustFormatter) -> Option<RustType> {
        None
    }

    /// The body of the function
    fn body(self, _f: &RustFormatter) -> String;

    /// The requirement key of this function (where it is sorted in the file)
    fn key(&self) -> RequirementKey;

    /// The visibility of the function
    fn visibility(&self) -> FunctionVisibility {
        FunctionVisibility::Private
    }

    /// The expression that is used to call the function with the given [Self::call_arguments].
    fn call_string(&self, f: &RustFormatter, args: Vec<String>) -> String {
        if self.method_of(f).is_some() {
            format!("{}.{}({})", args[0], self.name(f), args[1..].join(", "))
        } else {
            format!("{}({})", self.name(f), args.join(", "))
        }
    }

    /// Whether this function takes a &mut self reference (otherwise it takes &self if it is a method).
    fn mut_self(&self) -> bool {
        false
    }
}

pub(crate) enum FunctionVisibility {
    Private,
    Crate,
    Public,
}

impl FunctionVisibility {
    fn prefix_str(&self) -> &'static str {
        match self {
            FunctionVisibility::Private => "",
            FunctionVisibility::Crate => "pub(crate) ",
            FunctionVisibility::Public => "pub ",
        }
    }
}

/// Wrapper for types implementing the FunctionDefinition trait
/// to be able to generically implement the `Requirement` trait for it.
struct FD<F: FunctionDefinition>(F);

impl<F: FunctionDefinition> Requirement<RustFormatter> for FD<F> {
    fn key(&self) -> RequirementKey {
        self.0.key()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        let name = self.0.name(formatter);
        let method_of = self.0.method_of(formatter);
        let s = method_of
            .is_some()
            .then(|| {
                if self.0.mut_self() {
                    "&mut self,"
                } else {
                    "&self,"
                }
            })
            .unwrap_or("");
        let args = self
            .0
            .arguments(formatter)
            .into_iter()
            .map(|(name, ty)| format!("{name}: {}", formatter.rust_ty(ty)))
            .join(", ");
        let ret = self
            .0
            .returns(formatter)
            .map(|ty| formatter.rust_ty(ty))
            .unwrap_or_else(|| "()".into());
        let vis = self.0.visibility().prefix_str();
        let header = format!("{vis}fn {name}({s}{args}) -> {ret}");
        let body = self.0.body(formatter);
        let function = format!("{header} {{\n{body}\n}}");
        if let Some(of) = method_of {
            format!("impl {of} {{\n{function}\n}}")
        } else {
            function
        }
    }
}

/// Trait representing a struct definition
pub(crate) trait StructDefinition {
    fn key(&self) -> RequirementKey;

    /// The type name of the struct
    fn struct_name(&self, _f: &RustFormatter) -> String;

    /// The typical name of the argument/variable of this type.
    fn argument_name(&self, _f: &RustFormatter) -> String {
        self.struct_name(_f).to_lowercase()
    }

    /// The fields of the struct
    fn fields(&self, _f: &RustFormatter) -> Vec<(String, RustType)>;

    /// The visibility of the struct
    fn visibility(&self) -> FunctionVisibility {
        FunctionVisibility::Private
    }

    /// Returns the struct as a type
    fn as_ty(&self, _f: &RustFormatter) -> RustType {
        RustType::Other(self.struct_name(_f))
    }

    /// Returns the pair to use the struct as an argument to another function.
    fn as_argument(&self, _f: &RustFormatter) -> (String, RustType) {
        (self.argument_name(_f), self.as_ty(_f))
    }
}

struct ST<E: StructDefinition>(E);

impl<E: StructDefinition> Requirement<RustFormatter> for ST<E> {
    fn key(&self) -> RequirementKey {
        self.0.key()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        let vis = self.0.visibility().prefix_str();
        let name = self.0.struct_name(formatter);
        let fields = self
            .0
            .fields(formatter)
            .into_iter()
            .map(|(name, ty)| format!("{name}: {},", formatter.rust_ty(ty)))
            .join("\n");
        format!("{vis}struct {name} {{\n{fields}\n}}")
    }
}

pub(crate) struct Import(String);

impl Requirement<RustFormatter> for Import {
    fn key(&self) -> RequirementKey {
        RequirementKey::Import(self.0.clone())
    }

    fn format(self, _f: &RustFormatter) -> String {
        format!("use {};", self.0)
    }
}

pub(crate) enum RustType {
    Lola(Type),
    Other(String),
    Option(Box<RustType>),
    Result(Box<RustType>),
    Usize,
    Unit,
}

impl From<Type> for RustType {
    fn from(value: Type) -> Self {
        Self::Lola(value)
    }
}

impl RustFormatter {
    pub(crate) fn rust_ty(&self, ty: RustType) -> String {
        match ty {
            RustType::Lola(ty) => self.ty(ty),
            RustType::Other(s) => s,
            RustType::Option(ty) => format!("Option<{}>", self.rust_ty(*ty)),
            RustType::Result(ty) => {
                format!("Result<{}, {}", self.rust_ty(*ty), self.error_name())
            }
            RustType::Usize => "usize".to_string(),
            RustType::Unit => "()".to_string(),
        }
    }
}

impl RustType {
    pub(crate) fn optional(self) -> RustType {
        RustType::Option(Box::new(self))
    }

    pub(crate) fn error(self) -> RustType {
        RustType::Result(Box::new(self))
    }
}

impl RustFormatter {
    pub(crate) fn main_file(&self) -> PathBuf {
        self.output_folder.join("main.rs")
    }

    pub(crate) fn call_function<F: FunctionDefinition, P: AsRef<Path>>(
        &self,
        file: P,
        f: F,
        args: Vec<String>,
    ) -> String {
        let call = f.call_string(self, args);
        let fd = FD(f);
        self.add_requirement(file, fd);
        call
    }

    pub(crate) fn call_self_function<F: FunctionDefinition, P: AsRef<Path>>(
        &self,
        file: P,
        f: F,
        mut args: Vec<String>,
    ) -> String {
        args.insert(0, "self".into());
        self.call_function(file, f, args)
    }

    pub(crate) fn require_struct<E: StructDefinition, P: AsRef<Path>>(&self, file: P, s: E) {
        let ev = ST(s);
        self.add_requirement(file, ev);
    }

    pub(crate) fn parameter_arguments(&self, sr: StreamReference) -> Vec<(String, RustType)> {
        self.sr2parameters[&sr]
            .iter()
            .map(|p| (p.name.to_owned(), RustType::from(p.ty.clone())))
            .collect()
    }
}
