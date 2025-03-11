use crate::ir::Type;

trait TypeFormatter {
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
    fn type_tuple(&self, inner: Type) -> Self::Return;
}
