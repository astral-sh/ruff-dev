from pathlib import Path
p=Path('crates/ty_project/src/lib.rs')
s=p.read_text()
s=s.replace('if files.len() > workers {','if files.len() > workers && std::env::var_os("SIZE_ORDER").is_none() {')
stage="        // A cancelled check unwinds"
s=s.replace(stage,'''        use ruff_python_ast::visitor::{Visitor, walk_expr};
        use ruff_text_size::Ranged;
        use ty_python_semantic::{HasType, SemanticModel};
        struct Probe<'db> {
            db: &'db ProjectDatabase,
            model: SemanticModel<'db>,
            path: String,
        }
        impl<'a> Visitor<'a> for Probe<'_> {
            fn visit_expr(&mut self, e: &'a ruff_python_ast::Expr) {
                let display = e.inferred_type(&self.model).map(|ty| ty.display(self.db, &self.model.program_environment()).to_string());
                eprintln!("expr {} {:?} {:?}", self.path, e.range(), display);
                walk_expr(self, e);
            }
        }
        let mut ordered: Vec<_> = (&files).into_iter().collect();
        ordered.sort_by_key(|f| f.path(db).to_string());
        for file in ordered {
            let path = file.path(db).to_string();
            let pf = db.program_file(file);
            let ast = parsed_module(db, pf.python_file(db)).load(db);
            Probe { db, model: SemanticModel::new(db, pf), path }.visit_body(&ast.syntax().body);
        }
''' + stage)
p.write_text(s)
