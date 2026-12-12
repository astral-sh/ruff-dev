from pathlib import Path
p=Path("crates/ty_python_semantic/src/types/call/bind.rs")
s=p.read_text()
i=s.index('        for element in &mut self.elements {',s.index('        let tagged_target = match required_return_ty'))
j=s.index('        ControlFlow::Continue(())',i)
u=s[i:j].replace('        for element in &mut self.elements {','''        let mut conflict_at = None;
        for (index, element) in self.elements.iter_mut().enumerate() {''').replace('''                && result.has_conflicting_tag(db, target)
            {
                return ControlFlow::Break(());''','''                && conflict_at.is_none()
                && result.has_conflicting_tag(db, target)
            {
                conflict_at = Some(index);''')
s=s[:i]+u+'''        if let Some(index) = conflict_at {
            let len = self.elements.len();
            let succeeded = self.as_result(db).is_ok();
            let matches = self.return_type(db, env).is_assignable_to(db, env, required_return_ty.unwrap());
            let dictionaries = self.elements.iter().filter(|e| matches!(e.return_type(db, env), Type::TypedDict(_))).count();
            eprintln!("PROOF {len} {index} {succeeded} {matches} {dictionaries}");
            assert!(!succeeded || !matches);
        }

'''+s[j:]
p.write_text(s)
