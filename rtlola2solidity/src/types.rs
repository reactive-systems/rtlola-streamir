use streamir_lib::formatter::types::TypeFormatter;

use crate::SolidityFormatter;

impl TypeFormatter for SolidityFormatter {
    type Return = String;

    fn type_int(&self, bits: u16) -> Self::Return {
        todo!()
    }

    fn type_uint(&self, bits: u16) -> Self::Return {
        todo!()
    }

    fn type_bool(&self) -> Self::Return {
        todo!()
    }

    fn type_string(&self) -> Self::Return {
        todo!()
    }

    fn type_float32(&self) -> Self::Return {
        todo!()
    }

    fn type_float64(&self) -> Self::Return {
        todo!()
    }

    fn type_option(&self, inner: streamir_lib::ir::Type) -> Self::Return {
        todo!()
    }

    fn type_tuple(&self, inner: Vec<streamir_lib::ir::Type>) -> Self::Return {
        todo!()
    }

    fn type_fixed(&self, bits: u16) -> Self::Return {
        todo!()
    }

    fn type_ufixed(&self, bits: u16) -> Self::Return {
        todo!()
    }

    fn type_bytes(&self) -> Self::Return {
        todo!()
    }
}
