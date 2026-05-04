use itertools::Itertools;
use rtlola_streamir::{
    formatter::types::TypeFormatter,
    ir::{FixedTy, IntTy, UIntTy},
};

use crate::RustFormatter;

impl TypeFormatter for RustFormatter {
    type Return = String;

    fn type_int(&self, bits: IntTy) -> Self::Return {
        assert!(
            bits <= IntTy::Int64,
            "only ints up to 64 bits are supported in rust"
        );
        format!("i{bits}")
    }

    fn type_uint(&self, bits: UIntTy) -> Self::Return {
        assert!(
            bits <= UIntTy::UInt64,
            "only uints up to 64 bits are supported in rust"
        );
        format!("u{bits}")
    }

    fn type_bool(&self) -> Self::Return {
        "bool".into()
    }

    fn type_string(&self) -> Self::Return {
        "String".into()
    }

    fn type_float32(&self) -> Self::Return {
        "f32".into()
    }

    fn type_float64(&self) -> Self::Return {
        "f64".into()
    }

    fn type_option(&self, inner: rtlola_streamir::ir::Type) -> Self::Return {
        format!("Option<{}>", self.ty(inner))
    }

    fn type_tuple(&self, inner: Vec<rtlola_streamir::ir::Type>) -> Self::Return {
        format!("({})", inner.into_iter().map(|ty| self.ty(ty)).join(", "))
    }

    fn type_bytes(&self) -> Self::Return {
        "Vec<u8>".into()
    }

    fn type_fixed(&self, _bits: FixedTy) -> Self::Return {
        unimplemented!()
    }

    fn type_ufixed(&self, _bits: FixedTy) -> Self::Return {
        unimplemented!()
    }

    fn type_vec2(&self) -> Self::Return {
        unimplemented!()
    }

    fn type_vec3(&self) -> Self::Return {
        unimplemented!()
    }

    fn type_query_id(&self) -> Self::Return {
        todo!()
    }

    fn type_query_status(&self) -> Self::Return {
        todo!()
    }
}
