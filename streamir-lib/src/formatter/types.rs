use crate::ir::Type;

pub trait TypeFormatter {
    type Return;

    /// Defines how an integer type is represented in the target language
    fn type_int(&self, bits: u16) -> Self::Return;

    /// Defines how an unsigned integer type is represented in the target language
    fn type_uint(&self, bits: u16) -> Self::Return;

    /// Defines how a boolean type is represented in the target language
    fn type_bool(&self) -> Self::Return;

    /// Defines how a string type is represented in the target language
    fn type_string(&self) -> Self::Return;

    /// Defines how an 32-bit float type is represented in the target language
    fn type_float32(&self) -> Self::Return;

    /// Defines how an 64-bit float type is represented in the target language
    fn type_float64(&self) -> Self::Return;

    /// Defines how an optional type is represented in the target language
    fn type_option(&self, inner: Type) -> Self::Return;

    /// Defines how a tuple type is represented in the target language
    fn type_tuple(&self, inner: Vec<Type>) -> Self::Return;

    fn ty(&self, ty: Type) -> Self::Return {
        match ty {
            Type::Int(b) => self.type_int(b),
            Type::UInt(b) => self.type_uint(b),
            Type::Bool => self.type_bool(),
            Type::String => self.type_string(),
            Type::Float32 => self.type_float32(),
            Type::Float64 => self.type_float64(),
            Type::Option(inner) => self.type_option(*inner),
            Type::Tuple(items) => self.type_tuple(items),
        }
    }
}
