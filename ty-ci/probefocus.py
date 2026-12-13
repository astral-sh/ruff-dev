from pathlib import Path
p=Path('crates/ty_python_semantic/src/types/constraints/paths.rs')
s=p.read_text()
i=s.index("/// Two kinds of query result")
s=s[:i]+"""fn count(i:usize){
thread_local! { static STATS: std::cell::RefCell<[usize;3]> = const {std::cell::RefCell::new([0;3])};}
STATS.with_borrow_mut(|n|{
n[i]+=1;
if n.iter().sum::<usize>() %10000 == 0 { eprintln!("conflicts {n:?}");}
});
}

"""+s[i:]
s=s.replace("if row.conflicts & (1 << j) != 0 {","if row.conflicts & (1 << j) != 0 { count(0);")
s=s.replace("self.terminal_pairs.rows[i].conflicts |= 1 << j;", "count(1); self.terminal_pairs.rows[i].conflicts |= 1 << j;")
s=s.replace("SequentGroup::InputConflict(rule) => {","SequentGroup::InputConflict(rule) => { count(2);")
p.write_text(s)
