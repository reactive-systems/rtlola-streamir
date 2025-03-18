use crate::ir::{Guard, IfStmt, LivetimeEquivalences, Stmt};

use super::{ChangeSet, RewriteRule};

#[derive(Debug)]
pub(crate) struct RemoveIfs {}

impl RewriteRule for RemoveIfs {
    fn rewrite_stmt(
        &self,
        stmt: crate::ir::Stmt,
        _memory: &std::collections::HashMap<crate::ir::StreamReference, crate::ir::memory::Memory>,
        _liveness_equivalences: &LivetimeEquivalences,
    ) -> Result<(crate::ir::Stmt, super::ChangeSet), super::RewriteError> {
        match stmt {
            Stmt::If(IfStmt {
                guard,
                cons,
                alt: _,
            }) if matches!(guard, Guard::Constant(true)) => Ok((*cons, ChangeSet::local_change())),
            Stmt::If(IfStmt {
                guard,
                cons: _,
                alt,
            }) if matches!(guard, Guard::Constant(false)) => Ok((*alt, ChangeSet::local_change())),
            other => Ok((other, ChangeSet::default())),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        ir::parse::parse_ir,
        rewrite_rules::{remove_ifs::RemoveIfs, Rewriter},
    };

    #[test]
    fn constant_true() {
        let ir = parse_ir(
            "
		if true then
			input 0
		else
			input 1
		fi	
		",
        );
        let reference = parse_ir("input 0");
        let rewriter = Rewriter::new(vec![Box::new(RemoveIfs {})]);
        let (res, changed) = rewriter.apply(ir).unwrap();
        assert!(changed);
        assert!(res.stmt.eq(&reference.stmt));
    }

    #[test]
    fn constant_false() {
        let ir = parse_ir(
            "
		if false then
			input 0
		else
			input 1
		fi	
		",
        );
        let reference = parse_ir("input 1");
        let rewriter = Rewriter::new(vec![Box::new(RemoveIfs {})]);
        let (res, changed) = rewriter.apply(ir).unwrap();
        assert!(changed);
        assert!(res.stmt.eq(&reference.stmt));
    }

    #[test]
    fn no_constant() {
        let ir = parse_ir(
            "
		if @0 then
			input 0
		else
			input 1
		fi	
		",
        );
        let rewriter = Rewriter::new(vec![Box::new(RemoveIfs {})]);
        let (res, changed) = rewriter.apply(ir.clone()).unwrap();
        assert!(!changed);
        assert!(res.stmt.eq(&ir.stmt));
    }
}
